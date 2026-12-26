// Tela de gráficos: a mesma do app desktop (apps/desktop/src/stats/), em uma coluna.
// Tudo é calculado aqui a partir do histórico, das fotos diárias de estante/carrinho e do board
// sem filtro. No celular não há hover: tocar numa coluna mostra os números dela.

import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'agent_time_panel.dart';
import 'chart_parts.dart';
import 'periods.dart';
import 'project_series.dart';
import 'series.dart';
import 'stats_data.dart';
import 'usage_panel.dart';

void openStats(BuildContext context, ArcaStore store) {
  Navigator.push(context, MaterialPageRoute(builder: (_) => StatsScreen(store: store)));
}

class StatsScreen extends StatefulWidget {
  final ArcaStore store;
  const StatsScreen({super.key, required this.store});

  @override
  State<StatsScreen> createState() => _StatsScreenState();
}

class _StatsScreenState extends State<StatsScreen> {
  late final Future<(List<HistoryView>, List<StatusSnapshot>, Board)> _load = () async {
    final s = widget.store;
    return (await s.history(), await s.statusSnapshots(), await s.boardAll());
  }();

  Granularity _granularity = Granularity.week;
  bool _includeDaily = true;
  final Map<StatusSeries, bool> _visible = {for (final s in StatusSeries.values) s: true};
  int? _selectedBucket;
  int? _selectedWeekday;
  Granularity _projectGranularity = Granularity.day;
  final Set<String> _hiddenProjects = {};
  int? _selectedProjectBucket;

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Scaffold(
      body: SafeArea(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          ScreenHeader(
            'Gráficos',
            back: true,
            trailing: FilterChip(
              label: const Text('contar diárias'),
              selected: _includeDaily,
              showCheckmark: true,
              visualDensity: VisualDensity.compact,
              onSelected: (v) => setState(() => _includeDaily = v),
            ),
          ),
          Expanded(
            child: FutureBuilder(
              future: _load,
              builder: (context, snap) {
                if (snap.hasError) return Center(child: Text('${snap.error}', style: TextStyle(color: c.attention)));
                if (!snap.hasData) return const Center(child: CircularProgressIndicator());
                final (history, snapshots, board) = snap.data!;
                final data = StatsData.compute(history, snapshots, board, _granularity, _projectGranularity, _includeDaily);
                return ListView(padding: const EdgeInsets.fromLTRB(16, 4, 16, 28), children: [
                  _tiles(data),
                  const SizedBox(height: 14),
                  UsagePanel(store: widget.store),
                  const SizedBox(height: 14),
                  AgentTimePanel(store: widget.store),
                  const SizedBox(height: 14),
                  _timelinePanel(context, data),
                  const SizedBox(height: 12),
                  _projectPanel(context, data),
                  const SizedBox(height: 12),
                  _weekdayPanel(context, data),
                  const SizedBox(height: 12),
                  _rankedPanel('Carrinho por projeto', '${data.cartTotal}', data.cartByProject, data.cartTotal, 'Carrinho vazio.'),
                  const SizedBox(height: 12),
                  _rankedPanel('Estante por projeto', '${data.shelfTotal}', data.shelfByProject, data.shelfTotal, 'Estante vazia.'),
                  const SizedBox(height: 12),
                  _rankedPanel('Concluídas por projeto', 'desde o início', data.doneByProject, data.total, 'Nada concluído ainda.'),
                  const SizedBox(height: 12),
                  _rankedPanel('Concluídas por autor da tarefa', 'quem criou', data.doneByAuthor, data.total, 'Nada concluído ainda.', neutral: true),
                ]);
              },
            ),
          ),
        ]),
      ),
    );
  }

  Widget _tiles(StatsData d) {
    final avg = d.weeklyAverage.toStringAsFixed(1).replaceAll('.', ',').replaceFirst(RegExp(r',0$'), '');
    final tiles = [
      StatTile('Esta semana', '${d.thisWeek}', 'semana passada: ${d.lastWeek}'),
      StatTile('Média por semana', avg, 'últimas 8 semanas completas'),
      StatTile('Sequência', '${d.streak}', d.streak == 1 ? 'dia seguido concluindo algo' : 'dias seguidos concluindo algo'),
      StatTile('Concluídas no total', '${d.total}', '${percent(d.byAgent, d.total)} criadas por agentes'),
      StatTile('Abertas', '${d.cartTotal + d.shelfTotal}', '${d.cartTotal} no carrinho · ${d.shelfTotal} na estante'),
    ];
    // Dois por linha, com a mesma altura na linha; o último fica com a largura toda se sobrar sozinho.
    return Column(children: [
      for (var i = 0; i < tiles.length; i += 2) ...[
        if (i > 0) const SizedBox(height: 8),
        IntrinsicHeight(
          child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Expanded(child: tiles[i]),
            if (i + 1 < tiles.length) ...[const SizedBox(width: 8), Expanded(child: tiles[i + 1])],
          ]),
        ),
      ],
    ]);
  }

  Widget _timelinePanel(BuildContext context, StatsData d) {
    final c = context.arca;
    final shown = StatusSeries.values.where((s) => _visible[s]!).toList();
    final selected = _selectedBucket != null && _selectedBucket! < d.timeline.length ? d.timeline[_selectedBucket!] : null;
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const Text('Ao longo do tempo', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
        const SizedBox(height: 10),
        SegmentedButton<Granularity>(
          showSelectedIcon: false,
          style: const ButtonStyle(visualDensity: VisualDensity.compact),
          segments: const [
            ButtonSegment(value: Granularity.day, label: Text('Dia')),
            ButtonSegment(value: Granularity.week, label: Text('Semana')),
            ButtonSegment(value: Granularity.month, label: Text('Mês')),
          ],
          selected: {_granularity},
          onSelectionChanged: (s) => setState(() {
            _granularity = s.first;
            _selectedBucket = null;
          }),
        ),
        const SizedBox(height: 8),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final s in StatusSeries.values)
            SeriesToggle(
              label: seriesLabel[s]!,
              color: seriesColor(context, s),
              on: _visible[s]!,
              onTap: () => setState(() => _visible[s] = !_visible[s]!),
            ),
        ]),
        const SizedBox(height: 10),
        // Detalhe da coluna tocada, com altura fixa para o gráfico não pular.
        SizedBox(
          height: 36,
          child: selected == null
              ? Align(alignment: Alignment.centerLeft, child: Text('Toque numa coluna para ver os números.', style: TextStyle(fontSize: 12, color: c.muted)))
              : Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.center, children: [
                  Text(selected.tip, style: TextStyle(fontSize: 12, color: c.muted)),
                  Wrap(spacing: 12, children: [
                    for (final s in shown.reversed)
                      Row(mainAxisSize: MainAxisSize.min, children: [
                        Swatch(seriesColor(context, s)),
                        const SizedBox(width: 5),
                        Text('${seriesLabel[s]} ', style: const TextStyle(fontSize: 13)),
                        Text(selected.missing(s) ? '—' : '${selected.value(s)}', style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                      ]),
                  ]),
                ]),
        ),
        const SizedBox(height: 6),
        BarChart(
          stacks: [
            for (final b in d.timeline) [for (final s in shown) (seriesColor(context, s), b.value(s))],
          ],
          labels: d.timeline.map((b) => b.label).toList(),
          labelEvery: labelEvery(_granularity),
          selected: _selectedBucket,
          onTap: (i) => setState(() => _selectedBucket = _selectedBucket == i ? null : i),
        ),
        if (d.trackedSince != null && (_visible[StatusSeries.shelf]! || _visible[StatusSeries.cart]!)) ...[
          const SizedBox(height: 10),
          Text(
            'Estante e carrinho: tamanho da lista no fim de cada período, registrado desde '
            '${d.trackedSince!.split('-').reversed.join('/')}. Concluídas: histórico inteiro.',
            style: TextStyle(fontSize: 12, color: c.muted, height: 1.35),
          ),
        ],
      ]),
    );
  }

  Widget _weekdayPanel(BuildContext context, StatsData d) {
    final c = context.arca;
    final i = _selectedWeekday;
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          const Expanded(child: Text('Por dia da semana', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600))),
          Text(i == null ? 'desde o início' : '${weekdayLabels[i]}: ${d.byWeekday[i]} ${d.byWeekday[i] == 1 ? 'concluída' : 'concluídas'}',
              style: TextStyle(fontSize: 12, color: i == null ? c.muted : c.text)),
        ]),
        const SizedBox(height: 12),
        BarChart(
          stacks: [for (final n in d.byWeekday) [(c.accent, n)]],
          labels: weekdayLabels,
          labelEvery: 1,
          height: 130,
          selected: i,
          onTap: (n) => setState(() => _selectedWeekday = _selectedWeekday == n ? null : n),
        ),
      ]),
    );
  }

  Widget _granularityPicker(Granularity value, ValueChanged<Granularity> onChanged) => SegmentedButton<Granularity>(
        showSelectedIcon: false,
        style: const ButtonStyle(visualDensity: VisualDensity.compact),
        segments: const [
          ButtonSegment(value: Granularity.day, label: Text('Dia')),
          ButtonSegment(value: Granularity.week, label: Text('Semana')),
          ButtonSegment(value: Granularity.month, label: Text('Mês')),
        ],
        selected: {value},
        onSelectionChanged: (s) => onChanged(s.first),
      );

  Widget _projectPanel(BuildContext context, StatsData d) {
    final c = context.arca;
    final dark = Theme.of(context).brightness == Brightness.dark;
    Color colorOf(ProjectSeries s) => switch (s.kind) {
          ProjectKind.project => s.color!,
          ProjectKind.others => dark ? const Color(0xFF454C47) : const Color(0xFFC3C8C3),
          ProjectKind.none => c.idle,
        };
    final chart = d.projectChart;
    final shown = chart.series.where((s) => !_hiddenProjects.contains(s.key)).toList();
    final selected = _selectedProjectBucket != null && _selectedProjectBucket! < chart.buckets.length ? chart.buckets[_selectedProjectBucket!] : null;
    final selectedRows = selected == null ? <ProjectSeries>[] : shown.where((s) => (selected.counts[s.key] ?? 0) > 0).toList();
    final selectedTotal = selectedRows.fold(0, (sum, s) => sum + selected!.counts[s.key]!);

    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const Text('Projetos ao longo do tempo', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
        const SizedBox(height: 10),
        _granularityPicker(_projectGranularity, (g) => setState(() {
              _projectGranularity = g;
              _selectedProjectBucket = null;
            })),
        if (chart.series.isEmpty) ...[
          const SizedBox(height: 12),
          Text('Nenhuma concluída no período.', style: TextStyle(color: c.muted)),
        ] else ...[
          const SizedBox(height: 8),
          Wrap(spacing: 6, runSpacing: 6, children: [
            for (final s in chart.series)
              SeriesToggle(
                label: s.label,
                color: colorOf(s),
                on: !_hiddenProjects.contains(s.key),
                onTap: () => setState(() => _hiddenProjects.contains(s.key) ? _hiddenProjects.remove(s.key) : _hiddenProjects.add(s.key)),
              ),
          ]),
          const SizedBox(height: 10),
          // Altura mínima para o gráfico não pular nos períodos com poucos projetos; cresce quando
          // há mais projetos do que cabem em uma linha.
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 48),
            child: selected == null
                ? Align(alignment: Alignment.centerLeft, child: Text('Toque numa coluna para ver os projetos.', style: TextStyle(fontSize: 12, color: c.muted)))
                : Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Text('${selected.tip} · $selectedTotal ${selectedTotal == 1 ? 'concluída' : 'concluídas'}', style: TextStyle(fontSize: 12, color: c.muted)),
                    const SizedBox(height: 2),
                    Wrap(spacing: 12, runSpacing: 2, children: [
                      for (final s in selectedRows.reversed)
                        Row(mainAxisSize: MainAxisSize.min, children: [
                          Swatch(colorOf(s)),
                          const SizedBox(width: 5),
                          // Nome longo encolhe com reticências em vez de passar da largura.
                          Flexible(child: Text('${s.label} ', maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13))),
                          Text('${selected.counts[s.key]}', style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                        ]),
                    ]),
                  ]),
          ),
          const SizedBox(height: 6),
          BarChart(
            // De baixo para cima, na ordem das séries: a mesma em todas as colunas.
            stacks: [for (final b in chart.buckets) [for (final s in shown) (colorOf(s), b.counts[s.key] ?? 0)]],
            labels: chart.buckets.map((b) => b.label).toList(),
            labelEvery: labelEvery(_projectGranularity),
            selected: _selectedProjectBucket,
            onTap: (i) => setState(() => _selectedProjectBucket = _selectedProjectBucket == i ? null : i),
          ),
        ],
      ]),
    );
  }

  Widget _rankedPanel(String title, String hint, List<Ranked> rows, int total, String empty, {bool neutral = false}) {
    final c = context.arca;
    final max = rows.isEmpty ? 1 : rows.map((r) => r.count).reduce((a, b) => a > b ? a : b);
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Expanded(child: Text(title, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600))),
          Text(hint, style: TextStyle(fontSize: 12, color: c.muted, fontFamily: hint.startsWith(RegExp(r'\d')) ? mono : null)),
        ]),
        const SizedBox(height: 10),
        if (rows.isEmpty) Text(empty, style: TextStyle(color: c.muted)),
        for (final r in rows)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: RankedRow(row: r, max: max, total: total, color: neutral ? c.accent : (r.isNone ? c.idle : projectColor(r.name)), showDot: !neutral),
          ),
      ]),
    );
  }
}
