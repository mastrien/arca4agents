import 'dart:math' as math;

import '../models.dart';
import '../ui/dates.dart';

const agentNames = {'claude-code': 'Claude Code', 'codex': 'Codex', 'antigravity': 'Antigravity'};

const _weekdays = ['seg', 'ter', 'qua', 'qui', 'sex', 'sáb', 'dom'];

DateTime parseTime(String s) {
  final parts = s.split(' ');
  final d = parts[0].split('-').map(int.parse).toList();
  final t = (parts.length > 1 ? parts[1] : '00:00:00').split(':').map(int.parse).toList();
  return DateTime(d[0], d[1], d[2], t[0], t[1], t.length > 2 ? t[2] : 0);
}

String hhmm(DateTime t) => '${twoDigits(t.hour)}:${twoDigits(t.minute)}';

String dayLabel(DateTime t) => '${_weekdays[t.weekday - 1]} ${ddmm(t)}';

String durationLabel(Duration d) {
  final minutes = math.max(0, d.inMinutes);
  final days = minutes ~/ 1440, hours = minutes % 1440 ~/ 60, mins = minutes % 60;
  if (days > 0) return '${days}d ${hours}h';
  if (hours > 0) return '${hours}h ${mins}min';
  return '${mins}min';
}

String windowLabel(String key, int? minutes) {
  if (minutes == null) return key;
  final base = minutes % 1440 == 0
      ? '${minutes ~/ 1440} dias'
      : minutes % 60 == 0
          ? '${minutes ~/ 60} h'
          : '$minutes min';
  final extra = key.contains(':')
      ? key.split(':').first
      : key.startsWith('seven_day_')
          ? key.substring('seven_day_'.length)
          : null;
  return extra == null ? base : '$base · $extra';
}

class UsagePoint {
  final DateTime t;
  final double v;
  const UsagePoint(this.t, this.v);
}

class UsageSeries {
  final String agent, title;
  final int windowMinutes;
  final UsageSample latest;
  // Degraus: cada ponto vale até o próximo. As viradas conhecidas (resets_at) entram como
  // pontos em 0, porque a cota zera de fato nessa hora.
  final List<UsagePoint> points;
  const UsageSeries(this.agent, this.title, this.windowMinutes, this.latest, this.points);
}

List<UsageSeries> buildSeries(List<UsageSample> samples, DateTime now) {
  final groups = <String, List<UsageSample>>{};
  for (final s in samples) {
    groups.putIfAbsent('${s.agent}|${s.windowKey}', () => []).add(s);
  }
  final out = <UsageSeries>[];
  for (final list in groups.values) {
    list.sort((a, b) => a.sampledAt.compareTo(b.sampledAt));
    final points = <UsagePoint>[];
    for (var i = 0; i < list.length; i++) {
      final s = list[i];
      final t = parseTime(s.sampledAt);
      points.add(UsagePoint(t, s.usedPercent));
      final reset = s.resetsAt == null ? null : parseTime(s.resetsAt!);
      final next = i + 1 < list.length ? parseTime(list[i + 1].sampledAt) : now;
      if (reset != null && reset.isAfter(t) && reset.isBefore(next)) points.add(UsagePoint(reset, 0));
    }
    final latest = list.last;
    out.add(UsageSeries(
      latest.agent,
      '${agentNames[latest.agent] ?? latest.agent} · ${windowLabel(latest.windowKey, latest.windowMinutes)}',
      latest.windowMinutes ?? 1 << 40,
      latest,
      points,
    ));
  }
  // Agente, depois o grupo da chave (`gemini:weekly`, `x:primary`), depois o tamanho da janela.
  String group(UsageSeries s) => s.latest.windowKey.contains(':') ? s.latest.windowKey.split(':').first : '';
  out.sort((a, b) {
    final byAgent = a.agent.compareTo(b.agent);
    if (byAgent != 0) return byAgent;
    final byGroup = group(a).compareTo(group(b));
    return byGroup != 0 ? byGroup : a.windowMinutes.compareTo(b.windowMinutes);
  });
  return out;
}

/// Se a janela está oculta, pelo agente inteiro (`codex`) ou por ela (`antigravity|gemini:weekly`).
/// Mesma regra de `usage::is_hidden` no núcleo.
bool isUsageHidden(List<String> hidden, String agent, String windowKey) =>
    hidden.any((k) => k == agent || k == '$agent|$windowKey');

// Valor em `t`: o último ponto em ou antes dele; null antes da primeira leitura.
double? valueAt(List<UsagePoint> points, DateTime t) {
  double? found;
  for (final p in points) {
    if (p.t.isAfter(t)) break;
    found = p.v;
  }
  return found;
}
