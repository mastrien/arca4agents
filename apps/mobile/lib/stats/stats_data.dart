import '../models.dart';
import '../ui/dates.dart';
import 'periods.dart';
import 'project_series.dart';
import 'series.dart';

class Ranked {
  final String name;
  final int count;
  final bool isNone;
  const Ranked(this.name, this.count, this.isNone);
}

List<Ranked> _groupCount(Iterable<String?> keys, {String none = 'sem projeto'}) {
  final map = <String, int>{};
  for (final k in keys) {
    map[k ?? ''] = (map[k ?? ''] ?? 0) + 1;
  }
  final rows = map.entries.map((e) => Ranked(e.key.isEmpty ? none : e.key, e.value, e.key.isEmpty)).toList()
    ..sort((a, b) => b.count != a.count ? b.count - a.count : a.name.compareTo(b.name));
  return rows;
}

class StatsData {
  final int total, thisWeek, lastWeek, streak, byAgent, cartTotal, shelfTotal;
  final double weeklyAverage;
  final List<TimeBucket> timeline;
  final ProjectChart projectChart;
  final List<int> byWeekday;
  final List<Ranked> doneByProject, doneByAuthor, cartByProject, shelfByProject;
  final String? trackedSince;

  StatsData({
    required this.total,
    required this.thisWeek,
    required this.lastWeek,
    required this.streak,
    required this.byAgent,
    required this.cartTotal,
    required this.shelfTotal,
    required this.weeklyAverage,
    required this.timeline,
    required this.projectChart,
    required this.byWeekday,
    required this.doneByProject,
    required this.doneByAuthor,
    required this.cartByProject,
    required this.shelfByProject,
    required this.trackedSince,
  });

  factory StatsData.compute(List<HistoryView> history, List<StatusSnapshot> snapshots, Board board, Granularity g, Granularity projectG, bool includeDaily) {
    final today = parseDay(board.today);
    // O histórico só recebe as concluídas na virada do dia; as de hoje vêm do board.
    final all = [
      for (final h in history) DoneEntry(h.date.substring(0, 10), h.project, h.agent, h.daily),
      for (final t in board.done) DoneEntry(board.today, t.project, t.agent, t.daily),
    ];
    final done = includeDaily ? all : all.where((e) => !e.daily).toList();

    final thisWeek = isoDay(startOfWeek(today));
    final lastWeek = isoDay(addDays(startOfWeek(today), -7));
    final eightWeeksAgo = isoDay(addDays(startOfWeek(today), -56));
    String weekKey(DoneEntry e) => isoDay(startOfWeek(parseDay(e.day)));

    final days = done.map((e) => e.day).toSet();
    var streak = 0;
    var cursor = days.contains(board.today) ? today : addDays(today, -1); // hoje ainda pode entrar
    while (days.contains(isoDay(cursor))) {
      streak++;
      cursor = addDays(cursor, -1);
    }

    final byWeekday = List.filled(7, 0);
    for (final e in done) {
      byWeekday[parseDay(e.day).weekday - 1]++;
    }

    return StatsData(
      total: done.length,
      thisWeek: done.where((e) => weekKey(e) == thisWeek).length,
      lastWeek: done.where((e) => weekKey(e) == lastWeek).length,
      weeklyAverage: done.where((e) => e.day.compareTo(eightWeeksAgo) >= 0 && weekKey(e) != thisWeek).length / 8,
      streak: streak,
      byAgent: done.where((e) => e.agent != null).length,
      timeline: statusTimeline(done, snapshots, today, g),
      projectChart: buildProjectChart(done, today, projectG),
      trackedSince: snapshots.isEmpty ? null : snapshots.first.date,
      byWeekday: byWeekday,
      doneByProject: _groupCount(done.map((e) => e.project)),
      doneByAuthor: _groupCount(done.map((e) => e.agent ?? 'você')),
      cartByProject: _groupCount(board.cart.map((t) => t.project)),
      shelfByProject: _groupCount(board.shelf.map((t) => t.project)),
      cartTotal: board.cart.length,
      shelfTotal: board.shelf.length,
    );
  }
}
