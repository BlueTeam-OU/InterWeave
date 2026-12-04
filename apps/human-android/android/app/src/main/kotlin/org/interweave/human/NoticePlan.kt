// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
package org.interweave.human

/** One identity's notification, as the runtime decided it. */
internal class NoticeItem(
    /** The identity's key; empty when the notification names none. */
    val identity: String,
    /** Hidden on a locked screen outright; the runtime says so of every one. */
    val secret: Boolean,
    val title: String,
    /** The identity's name, with several held. */
    val subtext: String?,
)

/**
 * The group's summary: its content is [NoticePlan.public], and it holds
 * only the identities with news, which opening it names.
 */
internal class NoticeSummary(
    val withNews: List<String>,
)

/**
 * What to post for the notices: decided in the runtime
 * (`android-platform`'s `NoticePlan::encode`, which holds the format and
 * its tests); this reads it and holds no word of its own.
 */
internal class NoticePlan(
    /** The summary's one text, the lock screen's entry. */
    val public: String,
    val items: List<NoticeItem>,
    val summary: NoticeSummary?,
) {
    companion object {
        /** The empty string is the empty plan: every notice goes. */
        fun parse(encoded: String): NoticePlan {
            var public = ""
            val items = ArrayList<NoticeItem>()
            var summary: NoticeSummary? = null
            for (line in encoded.split('\n')) {
                val f = line.split('\t')
                when (f[0]) {
                    "P" -> public = f.getOrElse(1) { "" }
                    "C" -> items.add(
                        NoticeItem(
                            identity = f.getOrElse(1) { "" },
                            secret = f.getOrElse(2) { "0" } == "1",
                            title = f.getOrElse(3) { "" },
                            subtext = f.getOrElse(4) { "" }.ifEmpty { null },
                        ),
                    )
                    "S" -> summary = NoticeSummary(
                        withNews = f.getOrElse(1) { "" }
                            .split(NetworkService.NEWS_SEPARATOR)
                            .filter { it.isNotEmpty() },
                    )
                }
            }
            return NoticePlan(public, items, summary)
        }
    }
}
