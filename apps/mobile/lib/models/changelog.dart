import 'json.dart';

class ChangelogItem {
  final String? lead;
  final String text;

  const ChangelogItem({this.lead, required this.text});

  ChangelogItem.fromJson(Map<String, dynamic> j)
      : lead = j['lead'],
        text = j['text'];
}

class ReleaseEntry {
  final String version;
  final String label;
  final String? date;
  final bool unreleased;
  final List<ChangelogItem> items;

  const ReleaseEntry({
    required this.version,
    required this.label,
    this.date,
    required this.unreleased,
    required this.items,
  });

  ReleaseEntry.fromJson(Map<String, dynamic> j)
      : version = j['version'],
        label = j['label'],
        date = j['date'],
        unreleased = j['unreleased'],
        items = parseList(j['items'], ChangelogItem.fromJson);
}

class ChangelogView {
  final String currentVersion;
  final String? seenVersion;
  final bool hasUnread;
  final List<ReleaseEntry> releases;

  const ChangelogView({
    required this.currentVersion,
    this.seenVersion,
    required this.hasUnread,
    required this.releases,
  });

  ChangelogView.fromJson(Map<String, dynamic> j)
      : currentVersion = j['current_version'],
        seenVersion = j['seen_version'],
        hasUnread = j['has_unread'],
        releases = parseList(j['releases'], ReleaseEntry.fromJson);
}
