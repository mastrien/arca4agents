// Painéis que resumem o histórico inteiro: números, dia da semana e percentuais.
import 'package:flutter/material.dart';

import '../theme.dart';
import '../ui/common.dart';
import 'chart_parts.dart';
import 'periods.dart';
import 'stats_data.dart';

class StatTiles extends StatelessWidget {
  final StatsData data;

  const StatTiles({super.key, required this.data});

  @override
  Widget build(BuildContext context) {
    final avg = data.weeklyAverage.toStringAsFixed(1).replaceAll('.', ',').replaceFirst(RegExp(r',0$'), '');
    final tiles = [
      StatTile('Esta semana', '${data.thisWeek}', 'semana passada: ${data.lastWeek}'),
      StatTile('Média por semana', avg, 'últimas 8 semanas completas'),
      StatTile('Sequência', '${data.streak}', data.streak == 1 ? 'dia seguido concluindo algo' : 'dias seguidos concluindo algo'),
      StatTile('Concluídas no total', '${data.total}', '${percent(data.byAgent, data.total)} criadas por agentes'),
      StatTile('Abertas', '${data.cartTotal + data.shelfTotal}', '${data.cartTotal} no carrinho · ${data.shelfTotal} na estante'),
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
}

class WeekdayPanel extends StatelessWidget {
  final List<int> counts;
  final int? selected;
  final ValueChanged<int> onWeekday;

  const WeekdayPanel({super.key, required this.counts, required this.selected, required this.onWeekday});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final i = selected;
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          const Expanded(child: Text('Por dia da semana', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600))),
          Text(i == null ? 'desde o início' : '${weekdayLabels[i]}: ${counts[i]} ${counts[i] == 1 ? 'concluída' : 'concluídas'}',
              style: TextStyle(fontSize: 12, color: i == null ? c.muted : c.text)),
        ]),
        const SizedBox(height: 12),
        BarChart(
          stacks: [for (final n in counts) [(c.accent, n)]],
          labels: weekdayLabels,
          labelEvery: 1,
          height: 130,
          selected: i,
          onTap: onWeekday,
        ),
      ]),
    );
  }
}

class RankedPanel extends StatelessWidget {
  final String title;
  final String hint;
  final List<Ranked> rows;
  final int total;
  final String empty;
  final bool neutral;

  const RankedPanel({
    super.key,
    required this.title,
    required this.hint,
    required this.rows,
    required this.total,
    required this.empty,
    this.neutral = false,
  });

  @override
  Widget build(BuildContext context) {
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
