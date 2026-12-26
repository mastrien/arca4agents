import 'package:flutter/material.dart';

import '../theme.dart';
import '../ui/common.dart';
import 'chart_parts.dart';
import 'periods.dart';
import 'project_series.dart';

/// Concluídas por projeto ao longo do tempo. A tela guarda as escolhas, como em `TimelinePanel`.
class ProjectsPanel extends StatelessWidget {
  final ProjectChart chart;
  final Granularity granularity;
  final Set<String> hidden;
  final int? selectedBucket;
  final ValueChanged<Granularity> onGranularity;
  final ValueChanged<String> onToggle;
  final ValueChanged<int> onBucket;

  const ProjectsPanel({
    super.key,
    required this.chart,
    required this.granularity,
    required this.hidden,
    required this.selectedBucket,
    required this.onGranularity,
    required this.onToggle,
    required this.onBucket,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final shown = chart.series.where((s) => !hidden.contains(s.key)).toList();
    final selected = selectedBucket != null && selectedBucket! < chart.buckets.length ? chart.buckets[selectedBucket!] : null;

    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const Text('Projetos ao longo do tempo', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
        const SizedBox(height: 10),
        GranularityPicker(value: granularity, onChanged: onGranularity),
        if (chart.series.isEmpty) ...[
          const SizedBox(height: 12),
          Text('Nenhuma concluída no período.', style: TextStyle(color: c.muted)),
        ] else ...[
          const SizedBox(height: 8),
          Wrap(spacing: 6, runSpacing: 6, children: [
            for (final s in chart.series)
              SeriesToggle(
                label: s.label,
                color: _colorOf(context, s),
                on: !hidden.contains(s.key),
                onTap: () => onToggle(s.key),
              ),
          ]),
          const SizedBox(height: 10),
          // Altura mínima para o gráfico não pular nos períodos com poucos projetos; cresce quando
          // há mais projetos do que cabem em uma linha.
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 48),
            child: selected == null
                ? Align(alignment: Alignment.centerLeft, child: Text('Toque numa coluna para ver os projetos.', style: TextStyle(fontSize: 12, color: c.muted)))
                : _bucketDetails(context, selected, shown),
          ),
          const SizedBox(height: 6),
          BarChart(
            // De baixo para cima, na ordem das séries: a mesma em todas as colunas.
            stacks: [for (final b in chart.buckets) [for (final s in shown) (_colorOf(context, s), b.counts[s.key] ?? 0)]],
            labels: chart.buckets.map((b) => b.label).toList(),
            labelEvery: labelEvery(granularity),
            selected: selectedBucket,
            onTap: onBucket,
          ),
        ],
      ]),
    );
  }

  Widget _bucketDetails(BuildContext context, ProjectBucket selected, List<ProjectSeries> shown) {
    final c = context.arca;
    final selectedRows = shown.where((s) => (selected.counts[s.key] ?? 0) > 0).toList();
    final selectedTotal = selectedRows.fold(0, (sum, s) => sum + selected.counts[s.key]!);
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text('${selected.tip} · $selectedTotal ${selectedTotal == 1 ? 'concluída' : 'concluídas'}', style: TextStyle(fontSize: 12, color: c.muted)),
      const SizedBox(height: 2),
      Wrap(spacing: 12, runSpacing: 2, children: [
        for (final s in selectedRows.reversed)
          Row(mainAxisSize: MainAxisSize.min, children: [
            Swatch(_colorOf(context, s)),
            const SizedBox(width: 5),
            // Nome longo encolhe com reticências em vez de passar da largura.
            Flexible(child: Text('${s.label} ', maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13))),
            Text('${selected.counts[s.key]}', style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
          ]),
      ]),
    ]);
  }

  Color _colorOf(BuildContext context, ProjectSeries s) {
    final dark = Theme.of(context).brightness == Brightness.dark;
    return switch (s.kind) {
      ProjectKind.project => s.color!,
      ProjectKind.others => dark ? const Color(0xFF454C47) : const Color(0xFFC3C8C3),
      ProjectKind.none => context.arca.idle,
    };
  }
}
