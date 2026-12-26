import 'package:flutter/material.dart';

import '../theme.dart';
import '../ui/common.dart';
import 'chart_parts.dart';
import 'periods.dart';
import 'series.dart';

/// Estante, carrinho e concluídas ao longo do tempo. A tela guarda as escolhas, porque este painel
/// sai da árvore ao rolar.
class TimelinePanel extends StatelessWidget {
  final List<TimeBucket> buckets;
  final String? trackedSince;
  final Granularity granularity;
  final Map<StatusSeries, bool> visible;
  final int? selectedBucket;
  final ValueChanged<Granularity> onGranularity;
  final ValueChanged<StatusSeries> onToggle;
  final ValueChanged<int> onBucket;

  const TimelinePanel({
    super.key,
    required this.buckets,
    required this.trackedSince,
    required this.granularity,
    required this.visible,
    required this.selectedBucket,
    required this.onGranularity,
    required this.onToggle,
    required this.onBucket,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final shown = StatusSeries.values.where((s) => visible[s]!).toList();
    final selected = selectedBucket != null && selectedBucket! < buckets.length ? buckets[selectedBucket!] : null;
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const Text('Ao longo do tempo', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
        const SizedBox(height: 10),
        GranularityPicker(value: granularity, onChanged: onGranularity),
        const SizedBox(height: 8),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final s in StatusSeries.values)
            SeriesToggle(
              label: seriesLabel[s]!,
              color: seriesColor(context, s),
              on: visible[s]!,
              onTap: () => onToggle(s),
            ),
        ]),
        const SizedBox(height: 10),
        // Detalhe da coluna tocada, com altura fixa para o gráfico não pular.
        SizedBox(
          height: 36,
          child: selected == null
              ? Align(alignment: Alignment.centerLeft, child: Text('Toque numa coluna para ver os números.', style: TextStyle(fontSize: 12, color: c.muted)))
              : _bucketDetails(context, selected, shown),
        ),
        const SizedBox(height: 6),
        BarChart(
          stacks: [
            for (final b in buckets) [for (final s in shown) (seriesColor(context, s), b.value(s))],
          ],
          labels: buckets.map((b) => b.label).toList(),
          labelEvery: labelEvery(granularity),
          selected: selectedBucket,
          onTap: onBucket,
        ),
        if (trackedSince != null && (visible[StatusSeries.shelf]! || visible[StatusSeries.cart]!)) ...[
          const SizedBox(height: 10),
          Text(
            'Estante e carrinho: tamanho da lista no fim de cada período, registrado desde '
            '${trackedSince!.split('-').reversed.join('/')}. Concluídas: histórico inteiro.',
            style: TextStyle(fontSize: 12, color: c.muted, height: 1.35),
          ),
        ],
      ]),
    );
  }

  Widget _bucketDetails(BuildContext context, TimeBucket selected, List<StatusSeries> shown) {
    final c = context.arca;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.center, children: [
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
    ]);
  }
}
