// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton

import com.android.build.api.artifact.SingleArtifact

plugins {
    alias(libs.plugins.android.application)
}

// The repository's root, where the native library's cargo build runs.
val workspace: File = rootDir.resolve("../../..").canonicalFile
// Where that build's libraries land, one directory per variant and in it
// one per ABI: a variant's own, so a release APK can never package the
// debug library, which creates a first run's identity without asking
// (review of #255).
fun rustJniLibs(variant: String): Provider<Directory> =
    layout.buildDirectory.dir("rustJniLibs/${variant.lowercase()}")

// The release version (ADR-0065 decision 5): the root Cargo.toml's
// [workspace.package] version is its one committed place, and the APK's
// versionName is produced from it, never typed here. A pre-release
// (0.4.0-rc.1) is carried whole; build metadata is refused, since a tag
// carries none (decision 6) and release_android_apk.sh compares the
// versionName with the tag's version exactly.
val workspaceVersion: String = run {
    val manifest = rootProject.layout.projectDirectory.file("../../../Cargo.toml")
    var section = ""
    var version: String? = null
    for (line in providers.fileContents(manifest).asText.get().lines()) {
        Regex("""^\s*\[([^\]]+)]\s*(#.*)?$""").find(line)?.let { section = it.groupValues[1].trim() }
        if (section == "workspace.package") {
            Regex("""^\s*version\s*=\s*"([^"]*)"\s*(#.*)?$""").find(line)?.let { version = it.groupValues[1] }
        }
    }
    val found = checkNotNull(version) { "${manifest.asFile} has no [workspace.package] version" }
    // tools/ci/release_tag.sh's grammar, which the release run applies to the tag.
    val num = "(0|[1-9][0-9]*)"
    val ident = "($num|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
    check(Regex("""^$num\.$num\.$num(-$ident(\.$ident)*)?$""").matches(found)) {
        "the workspace version '$found' is not MAJOR.MINOR.PATCH[-pre-release] (Semantic Versioning 2.0.0, no build metadata)"
    }
    found
}

android {
    namespace = "org.interweave.human"
    compileSdk = 36
    // The NDK the pins name (tools/host/android/android-toolchain.pins),
    // also the one that strips the native library's debug symbols.
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "org.interweave.human"
        // API 30: the oldest the Stage 17 spikes ran on (SPIKE-008, -009).
        minSdk = 30
        // API 34+ enforces the remoteMessaging foreground-service type
        // (ADR-0041); 36 is Play's floor from 2026-08-31.
        targetSdk = 36
        // Not a version (ADR-0065 decision 5): the counter Android orders
        // installs by, raised by one in a commit for every APK published,
        // pre-releases included, never reused and never derived from
        // versionName. 1 was v0.1.0's APK, 2 v0.2.0's, 3 v0.3.0's,
        // 4 v0.4.0's; 5 is v0.5.0's.
        versionCode = 5
        versionName = workspaceVersion
        // The android-e2e cases' runner (src/androidTest/, tests/android-e2e's
        // src/adb.rs): one case per `am instrument`, in the app's process.
        testInstrumentationRunner = "org.interweave.human.test.E2eCase"
        ndk {
            // The phones this client is built for (plan section 20).
            abiFilters += "arm64-v8a"
        }
    }

    sourceSets {
        listOf("Debug", "Release").forEach { variant ->
            getByName(variant.lowercase()) {
                jniLibs.directories += rustJniLibs(variant).get().asFile.path
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

// The native library, built by cargo-ndk for every ABI above: the debug
// variant from cargo's dev profile at the release opt-level, the release
// variant from --release.
listOf("Debug", "Release").forEach { variant ->
    val cargo = tasks.register<Exec>("cargoNdk$variant") {
        group = "build"
        description = "Builds the native library for the $variant variant."
        workingDir = workspace
        val sdk = androidComponents.sdkComponents
        doFirst {
            // Every name cargo-ndk 4.1.2 reads an NDK from, all set to the
            // NDK AGP resolved (the pin): cargo-ndk takes the first one set
            // and only warns about the rest, and a CI runner's image exports
            // some of these names at an NDK of its own (ANDROID_NDK_ROOT
            // at 27.3 beside the pin, CI 2026-11-04), which would otherwise
            // reach the build beside the pin.
            val ndk = sdk.ndkDirectory.get().asFile.path
            listOf("ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_NDK_PATH", "NDK_HOME").forEach {
                environment(it, ndk)
            }
            // Slint's Android backend compiles a Java helper against this
            // (it needs API 33's classes; left to itself it takes the
            // lowest platform installed).
            environment(
                "ANDROID_JAR",
                sdk.sdkDirectory.get().asFile.resolve("platforms/android-36/android.jar").path,
            )
            // The debug library is optimised too: unoptimised, opening a
            // conversation holding one long message stalled the A40's UI
            // thread 7.7 to 12.3 s, two of them ANRs, where the optimised
            // library took 1.41 s (device-runs/2026-11-04-samsung-a40.md,
            // "The pane on an optimised build"). Only the opt-level moves:
            // the dev profile's debug assertions and overflow checks stay,
            // and so does everything --release would drop.
            if (variant == "Debug") environment("CARGO_PROFILE_DEV_OPT_LEVEL", "3")
            // The library is linked with -z defs, so that a symbol none of
            // its NEEDED libraries defines fails the link here rather than
            // dlopen on the phone. A cdylib links with undefined symbols allowed, so
            // when the prebuilt Skia of skia-bindings 0.157 (Slint 1.19.1,
            // 3f051a17e) referenced libc++'s std::__ndk1::__hash_memory,
            // which NDK 28.2's libc++_static does not define, every APK of
            // main built, passed CI, and died at start on the Pixel
            // (UnsatisfiedLinkError in Native.<clinit>, 2026-12-29).
            // Measured 2026-12-29, and re-run by no check: with this
            // variable set, cargo-ndk 4.1.2's build of the library ran one
            // rustc carrying link-arg=-Wl,-z,defs (cargo -v), and on NDK
            // 28.2 the link failed naming __hash_memory. A change to how
            // the flag reaches cargo is measured the same two ways.
            // RUSTFLAGS and CARGO_ENCODED_RUSTFLAGS take precedence over a
            // target's rustflags whenever they are set, an empty value
            // included, and would drop the flag unseen: either one present
            // refuses the build instead.
            for (name in listOf("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")) {
                check(System.getenv(name) == null) {
                    "$name is set (an empty value too); it would replace the -z defs link check of the native library"
                }
            }
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS", "-C link-arg=-Wl,-z,defs")
        }
        // The release build is optimised; the debug build's Service
        // creates a first run's identity without asking (jni.rs's
        // FirstRun::Create), so a case starts with no person at step 7's
        // onboarding, and only it does. Both write the same first-run
        // profile (android-platform's provision_profile).
        // The debug build also carries the instrumentation's case entry
        // (e2e-cases, src/e2e.rs) and the views' trace to logcat for the
        // screen-driving tests (ui-trace); the release build carries none
        // of them, which verifyReleaseNative below checks of the library
        // it packages.
        val profile =
            if (variant == "Release") listOf("--release") else listOf("--features", "dev-stand-ins,e2e-cases,ui-trace")
        // --locked: the library is built from the reviewed Cargo.lock, as
        // every other cargo build here is (CI's `cargo check --locked` for
        // this target included); a lockfile the build would rewrite is a
        // failure, not a silent new dependency set in the APK.
        commandLine(
            listOf(
                "cargo", "ndk", "-t", "arm64-v8a", "-P", "30",
                "-o", rustJniLibs(variant).get().asFile.path,
                "build", "--locked", "-p", "interweave-human-android",
            ) + profile,
        )
    }
    tasks.matching { it.name == "merge${variant}JniLibFolders" }.configureEach {
        dependsOn(cargo)
    }
}

// The release library names no android-e2e entry: the instrumentation's
// case entry is the debug build's alone (DECISION 01a12770's invariant
// for the APK; the Cargo graph's own check is devex-tooling's). Nor the
// views' trace: every line it writes starts with "ui-trace", ui-slint's
// trace::PREFIX, so a library that could write one carries the marker.
// Nor the debug hooks' native entry (app/src/debug's DebugHooks).
// And it does carry the first-run profile's writer, whose document opens
// with the marker below (profile-config's EMBEDDED_DOCUMENT_MARKER, which
// embedded_document starts with; the two are kept equal by hand): the release
// libraries of v0.1.0 and v0.2.0 had none, so a fresh install wrote no
// profile and its onboarding could seal no identity (j96).
val verifyReleaseNative = tasks.register("verifyReleaseNative") {
    group = "verification"
    description = "Fails if the release native library carries the android-e2e case entry, the views' trace or a debug hook, or lacks the first-run profile's writer."
    dependsOn("cargoNdkRelease")
    val library = rustJniLibs("Release").map { it.file("arm64-v8a/libinterweave_human_android.so") }
    inputs.file(library)
    doLast {
        val bytes = library.get().asFile.readBytes().toString(Charsets.ISO_8859_1)
        for (name in listOf(
                "Java_org_interweave_human_test_E2eCase_run",
                "interweave_android_e2e_cases",
                "ui-trace",
                "Java_org_interweave_human_DebugHooks",
                // The hold of the identity add (android-platform's add_hold)
                // says this line; a library that could say it carries the gate.
                "identity add: held by the debug hook",
                "identity add: refused by the debug hook",
                // The contacts seed (android-platform's contacts_hook)
                // says its lines with this; a library that could say it
                // carries the seed.
                "contacts hook: ",
                // The Leave and Move races and the send hold
                // (android-platform's race_hook) say their lines with
                // these; a library that could say them carries the hooks.
                "race hook: ",
                "send hook: ",
            )) {
            check(!bytes.contains(name)) { "the release native library carries $name" }
        }
        val firstRun = "# Written on first run by the Android client"
        check(bytes.contains(firstRun)) { "the release native library writes no first-run profile" }
    }
}
tasks.matching { it.name == "mergeReleaseJniLibFolders" }.configureEach {
    dependsOn(verifyReleaseNative)
}

// The APK's own versionName against the workspace version, read from the
// merged manifest the APK is packaged with: a value set anywhere else -- a
// hand edit of defaultConfig above, a variant or a manifest overriding it
// -- fails the assemble (ADR-0065: a test that fails when its value and the
// workspace's differ). release_android_apk.sh checks the signed APK again,
// against a manifest read of its own.
androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val verify = tasks.register("verify${name}VersionName") {
            group = "verification"
            description = "Fails if the ${variant.name} APK's versionName is not the workspace version."
            val merged = variant.artifacts.get(SingleArtifact.MERGED_MANIFEST)
            // Plain values for the action: the Variant itself holds the
            // project's services, which the configuration cache cannot
            // store (review of #404).
            val variantName = variant.name
            val expected = workspaceVersion
            inputs.file(merged)
            doLast {
                val found = Regex("""android:versionName="([^"]*)"""")
                    .find(merged.get().asFile.readText())?.groupValues?.get(1)
                check(found == expected) {
                    "the $variantName APK's versionName is '$found', not the workspace version $expected"
                }
            }
        }
        tasks.matching { it.name == "assemble$name" }.configureEach { dependsOn(verify) }
    }
}

// The APK's permissions against permissions.allow, read from the merged
// manifest: a permission a library's own manifest merges in is visible
// there and nowhere in the tree, so the source-manifest check
// (tools/checks/check_android_contacts_and_backup.py) cannot see it
// (plan section 29's carry, #436). Every <uses-permission> and
// <uses-permission-sdk-23> must be on the list, and no <permission> may
// be defined at all, which is that check's rule for the source manifests.
// The list file names the permissions so this script does not: that
// check reads the script for the camera's names.
//
// The judgement is an object rather than the task's own action so that
// verifyMergedPermissionsRefusal can hold it to planted manifests on
// every assemble: the real manifests pass, so a run on them alone would
// stay green with the refusal broken. An object, not a script function,
// since a task action calling the script's own function captures the
// script, which the configuration cache cannot store.
object MergedPermissions {
    const val ANDROID_NS = "http://schemas.android.com/apk/res/android"

    fun allowed(allowFile: File): Set<String> {
        val names = allowFile.readLines()
            .map { it.trim() }
            .filter { it.isNotEmpty() && !it.startsWith("#") }
            .toSet()
        check(names.isNotEmpty()) { "$allowFile names no permission; an empty list is not a read one" }
        return names
    }

    fun verify(manifest: File, allowFile: File, label: String) {
        val allowed = allowed(allowFile)
        val factory = javax.xml.parsers.DocumentBuilderFactory.newInstance()
        factory.isNamespaceAware = true
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        val doc = factory.newDocumentBuilder().parse(manifest)
        val problems = mutableListOf<String>()
        for (tag in listOf("uses-permission", "uses-permission-sdk-23", "permission")) {
            val nodes = doc.getElementsByTagName(tag)
            for (i in 0 until nodes.length) {
                val perm = (nodes.item(i) as org.w3c.dom.Element).getAttributeNS(ANDROID_NS, "name")
                if (tag == "permission") {
                    problems += "<permission> defines $perm; the app defines no permission of its own"
                } else if (perm !in allowed) {
                    problems += "<$tag> names $perm, which permissions.allow does not"
                }
            }
        }
        check(problems.isEmpty()) {
            "the $label merged manifest:\n  " + problems.joinToString("\n  ")
        }
    }
}

// MergedPermissions held to manifests planted for it: one of permitted
// names passes, and each way out -- an unlisted <uses-permission>, an
// unlisted <uses-permission-sdk-23>, a <permission> defined, an empty
// list -- fails naming what it found. What this cannot see is the
// variant tasks' call of verify on the real artifact, which the host run
// recorded on #694 showed refusing.
val verifyMergedPermissionsRefusal = tasks.register("verifyMergedPermissionsRefusal") {
    group = "verification"
    description = "Fails if the merged-manifest permission check passes a manifest it must refuse."
    val allowFile = layout.projectDirectory.file("permissions.allow").asFile
    doLast {
        val dir = temporaryDir
        fun manifest(name: String, body: String): File = File(dir, "$name.xml").apply {
            writeText(
                "<manifest xmlns:android=\"${MergedPermissions.ANDROID_NS}\" package=\"org.interweave.probe\">\n" +
                    body + "\n</manifest>\n"
            )
        }
        val listed = MergedPermissions.allowed(allowFile).first()
        MergedPermissions.verify(
            manifest("listed", """<uses-permission android:name="$listed"/>
                <uses-permission-sdk-23 android:name="$listed"/>"""),
            allowFile, "listed",
        )
        val refusals = listOf(
            manifest("uses", """<uses-permission android:name="org.interweave.probe.UNLISTED"/>""") to
                "<uses-permission> names org.interweave.probe.UNLISTED",
            manifest("sdk23", """<uses-permission-sdk-23 android:name="org.interweave.probe.UNLISTED"/>""") to
                "<uses-permission-sdk-23> names org.interweave.probe.UNLISTED",
            manifest("defines", """<permission android:name="org.interweave.probe.OWN"/>""") to
                "<permission> defines org.interweave.probe.OWN",
        )
        for ((planted, expected) in refusals) {
            val refused = runCatching { MergedPermissions.verify(planted, allowFile, "planted") }.exceptionOrNull()
            check(refused?.message?.contains(expected) == true) {
                "the merged-manifest check passed ${planted.name}, which it must refuse with \"$expected\" (got: ${refused?.message})"
            }
        }
        val empty = File(dir, "empty.allow").apply { writeText("# nothing\n") }
        val refused = runCatching { MergedPermissions.verify(manifest("none", ""), empty, "planted") }.exceptionOrNull()
        check(refused?.message?.contains("names no permission") == true) {
            "the merged-manifest check took an empty permissions.allow (got: ${refused?.message})"
        }
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val verify = tasks.register("verify${name}MergedPermissions") {
            group = "verification"
            description = "Fails if the ${variant.name} APK's merged manifest holds a permission permissions.allow does not name."
            val merged = variant.artifacts.get(SingleArtifact.MERGED_MANIFEST)
            val allowFile = layout.projectDirectory.file("permissions.allow").asFile
            // Plain values only (the configuration cache; review of #404).
            val label = "${variant.name} APK's"
            inputs.file(merged)
            inputs.file(allowFile)
            dependsOn(verifyMergedPermissionsRefusal)
            doLast { MergedPermissions.verify(merged.get().asFile, allowFile, label) }
        }
        // On the APK's packaging, which installDebug reaches without
        // assembleDebug (measured: -m installDebug lists no assemble). An
        // app bundle merges its own manifest and is not checked; the
        // project builds none (packaging/android).
        tasks.matching { it.name == "package$name" }.configureEach { dependsOn(verify) }
    }
}
