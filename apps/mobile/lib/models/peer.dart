class Peer {
  final String device;
  final String name;
  final String url;
  final String? lastSyncedAt;

  Peer.fromJson(Map<String, dynamic> j)
      : device = j['device'],
        name = j['name'],
        url = j['url'],
        lastSyncedAt = j['last_synced_at'];

  String get primaryUrl => url.split(' ').first;

  /// "há 3 min", a partir de `last_synced_at` (hora local, "AAAA-MM-DD HH:MM:SS").
  String get lastSyncedLabel {
    final at = DateTime.tryParse(lastSyncedAt?.replaceFirst(' ', 'T') ?? '');
    if (at == null) return 'nunca sincronizado';
    final minutes = DateTime.now().difference(at).inMinutes;
    if (minutes < 1) return 'sincronizado agora';
    if (minutes < 60) return 'sincronizado há $minutes min';
    if (minutes < 60 * 24) return 'sincronizado há ${minutes ~/ 60} h';
    return 'sincronizado há ${minutes ~/ (60 * 24)} dias';
  }
}
