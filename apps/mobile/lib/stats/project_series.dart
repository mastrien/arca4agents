import 'package:flutter/material.dart';

import '../theme.dart';
import 'periods.dart';
import 'series.dart';

enum ProjectKind { project, others, none }

/// Uma série do gráfico de concluídas por projeto: um projeto, "outros" ou "sem projeto".
class ProjectSeries {
  final String key, label;
  final ProjectKind kind;
  final Color? color; // só nos projetos; "outros" e "sem projeto" usam cores do tema
  final int total; // concluídas no período inteiro (ordem da pilha)
  const ProjectSeries(this.key, this.label, this.kind, this.color, this.total);
}

class _ProjectBucket {
  final String label, tip;
  final Map<String, int> counts; // chave da série → concluídas no período
  const _ProjectBucket(this.label, this.tip, this.counts);
}

class ProjectChart {
  final List<ProjectSeries> series;
  final List<_ProjectBucket> buckets;
  const ProjectChart(this.series, this.buckets);
}

const _maxProjectSeries = 6;

/// Cores distintas para os projetos de um gráfico, em ordem: cada um fica com a sua cor de
/// sempre (`projectColor`) se ela ainda estiver livre, senão com a próxima livre da paleta. O
/// cinza da paleta só vale como cor própria, porque se confunde com "sem projeto" e "outros".
@visibleForTesting
List<Color> distinctProjectColors(List<String> names) {
  final fallback = projectPalette.where((c) => c != const Color(0xFF5A615C)).toList();
  final used = <Color>{};
  return [
    for (final name in names)
      () {
        var color = projectColor(name);
        if (used.contains(color)) color = fallback.firstWhere((c) => !used.contains(c), orElse: () => color);
        used.add(color);
        return color;
      }(),
  ];
}

const _noneKey = '\u0000sem';
const _othersKey = '\u0000outros';

/// Séries e colunas do gráfico de concluídas por projeto. A ordem da pilha é a mesma em todas
/// as colunas: o projeto com mais concluídas no período fica embaixo; "outros" e "sem projeto"
/// ficam em cima. As cores são distintas dentro do gráfico: cada projeto fica com a sua cor de
/// sempre se ela estiver livre, senão com a próxima livre (a cor vem de um hash do nome, e
/// projetos diferentes colidem). Mesma regra de `projectChart` no desktop.
ProjectChart buildProjectChart(List<DoneEntry> entries, DateTime today, Granularity g) {
  final ps = chartPeriods(today, g);
  final inRange = {for (final p in ps) p.key};
  final entriesIn = entries.where((e) => inRange.contains(periodKey(parseDay(e.day), g))).toList();

  final totals = <String, int>{};
  for (final e in entriesIn) {
    if (e.project != null) totals[e.project!] = (totals[e.project!] ?? 0) + 1;
  }
  // Empate: nome em minúsculas por unidade de código, igual ao desktop, para as cores dos
  // projetos empatados serem as mesmas nos dois aparelhos.
  int byName(String a, String b) {
    final lower = a.toLowerCase().compareTo(b.toLowerCase());
    return lower != 0 ? lower : a.compareTo(b);
  }
  final ranked = totals.entries.toList()..sort((a, b) => b.value != a.value ? b.value - a.value : byName(a.key, b.key));
  final named = ranked.take(ranked.length > _maxProjectSeries ? _maxProjectSeries - 1 : _maxProjectSeries).toList();
  final shownNames = {for (final e in named) e.key};
  String seriesOf(String? project) => project == null ? _noneKey : shownNames.contains(project) ? project : _othersKey;

  final colors = distinctProjectColors([for (final e in named) e.key]);
  final series = <ProjectSeries>[
    for (final (i, e) in named.indexed) ProjectSeries(e.key, e.key, ProjectKind.project, colors[i], e.value),
  ];
  final othersTotal = entriesIn.where((e) => seriesOf(e.project) == _othersKey).length;
  if (othersTotal > 0) series.add(ProjectSeries(_othersKey, 'outros (${ranked.length - named.length})', ProjectKind.others, null, othersTotal));
  final noneTotal = entriesIn.where((e) => e.project == null).length;
  if (noneTotal > 0) series.add(ProjectSeries(_noneKey, 'sem projeto', ProjectKind.none, null, noneTotal));

  final byPeriod = <String, Map<String, int>>{};
  for (final e in entriesIn) {
    final counts = byPeriod.putIfAbsent(periodKey(parseDay(e.day), g), () => {});
    final k = seriesOf(e.project);
    counts[k] = (counts[k] ?? 0) + 1;
  }
  return ProjectChart(series, [for (final p in ps) _ProjectBucket(p.label, p.tip, byPeriod[p.key] ?? const {})]);
}
