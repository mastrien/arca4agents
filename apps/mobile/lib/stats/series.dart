import 'package:flutter/material.dart';

import '../models.dart';
import '../ui/dates.dart';
import 'periods.dart';

class DoneEntry {
  final String day; // AAAA-MM-DD
  final String? project, agent;
  final bool daily;
  const DoneEntry(this.day, this.project, this.agent, this.daily);
}

enum StatusSeries { shelf, cart, done }

const seriesLabel = {StatusSeries.shelf: 'Estante', StatusSeries.cart: 'Carrinho', StatusSeries.done: 'Concluídas'};

// Slots 1-3 da paleta categórica validada (todos os pares passam no teste de daltonismo nos dois
// modos); o modo escuro tem degraus próprios. As mesmas do desktop.
Color seriesColor(BuildContext context, StatusSeries s) {
  final dark = Theme.of(context).brightness == Brightness.dark;
  return switch (s) {
    StatusSeries.shelf => dark ? const Color(0xFF3987E5) : const Color(0xFF2A78D6),
    StatusSeries.cart => dark ? const Color(0xFFD95926) : const Color(0xFFEB6834),
    StatusSeries.done => dark ? const Color(0xFF199E70) : const Color(0xFF1BAF7A),
  };
}

class TimeBucket {
  final String label, tip;
  final int done; // concluídas durante o período
  final int? shelf, cart; // tamanho no fim do período; null antes da primeira foto
  const TimeBucket(this.label, this.tip, this.done, this.shelf, this.cart);

  int value(StatusSeries s) => switch (s) { StatusSeries.shelf => shelf ?? 0, StatusSeries.cart => cart ?? 0, StatusSeries.done => done };
  bool missing(StatusSeries s) => s != StatusSeries.done && (s == StatusSeries.shelf ? shelf : cart) == null;
}

// Estado da lista no fim do dia `key`: a foto desse dia ou a última antes dele, porque um dia sem
// foto é um dia sem escritas nas tarefas.
StatusSnapshot? _snapshotAt(List<StatusSnapshot> snapshots, String key) {
  StatusSnapshot? found;
  for (final s in snapshots) {
    if (s.date.compareTo(key) > 0) break;
    found = s;
  }
  return found;
}

List<TimeBucket> statusTimeline(List<DoneEntry> entries, List<StatusSnapshot> snapshots, DateTime today, Granularity g) {
  final counts = <String, int>{};
  for (final e in entries) {
    final k = periodKey(parseDay(e.day), g);
    counts[k] = (counts[k] ?? 0) + 1;
  }
  // A foto de estante/carrinho vale para o último dia do período (no máximo hoje).
  return [
    for (final p in chartPeriods(today, g))
      () {
        final snap = _snapshotAt(snapshots, isoDay(p.end.isAfter(today) ? today : p.end));
        return TimeBucket(p.label, p.tip, counts[p.key] ?? 0, snap?.shelf, snap?.cart);
      }(),
  ];
}
