import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../theme.dart';
import '../ui/common.dart';
import 'periods.dart';
import 'stats_data.dart';

String percent(int part, int total) {
  if (total == 0) return '0%';
  final p = part / total * 100;
  return p > 0 && p < 1 ? '<1%' : '${p.round()}%';
}

// Escala do eixo: passos de 1, 2 ou 5 × 10^k, uns 4 intervalos.
({int top, List<int> ticks}) _niceScale(num max) {
  if (max <= 0) return (top: 4, ticks: [0, 2, 4]);
  final raw = max / 4;
  var pow = 1;
  while (pow * 10 <= raw) {
    pow *= 10;
  }
  final step = [1, 2, 5, 10].map((m) => m * pow).firstWhere((s) => s >= raw, orElse: () => pow * 10);
  final top = (max / step).ceil() * step;
  return (top: top, ticks: [for (var t = 0; t <= top; t += step) t]);
}

class StatTile extends StatelessWidget {
  final String label, value, note;
  const StatTile(this.label, this.value, this.note, {super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(label, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.muted)),
        Text(value, style: const TextStyle(fontSize: 26, fontWeight: FontWeight.w600, height: 1.2, fontFeatures: [FontFeature.tabularFigures()])),
        Text(note, style: TextStyle(fontSize: 12, color: c.muted), maxLines: 2),
      ]),
    );
  }
}

class Swatch extends StatelessWidget {
  final Color? color;
  final Color? outline;
  const Swatch(this.color, {super.key, this.outline});

  @override
  Widget build(BuildContext context) => Container(
        width: 10,
        height: 10,
        decoration: BoxDecoration(
          color: color,
          borderRadius: BorderRadius.circular(3),
          border: outline != null ? Border.all(color: outline!, width: 1.5) : null,
        ),
      );
}

/// Liga/desliga uma categoria. Desligada, a amostra vira só contorno (a largura não muda).
class SeriesToggle extends StatelessWidget {
  final String label;
  final Color color;
  final bool on;
  final VoidCallback onTap;
  const SeriesToggle({super.key, required this.label, required this.color, required this.on, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Semantics(
      button: true,
      toggled: on,
      child: Material(
        color: c.surface,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8), side: BorderSide(color: c.line)),
        child: InkWell(
          borderRadius: BorderRadius.circular(8),
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
            child: Row(mainAxisSize: MainAxisSize.min, children: [
              on ? Swatch(color) : Swatch(null, outline: c.idle),
              const SizedBox(width: 7),
              // Nome de projeto longo encolhe com reticências em vez de passar da largura.
              Flexible(child: Text(label, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: on ? c.text : c.muted))),
            ]),
          ),
        ),
      ),
    );
  }
}

/// Barras verticais; cada coluna é uma pilha de (cor, valor), de baixo para cima.
class BarChart extends StatelessWidget {
  final List<List<(Color, num)>> stacks;
  final List<String> labels;
  final int labelEvery;
  final double height;
  final int? selected;
  final ValueChanged<int> onTap;

  const BarChart({super.key, required this.stacks, required this.labels, required this.labelEvery, required this.onTap, this.selected, this.height = 180});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final totals = [for (final s in stacks) s.fold<num>(0, (sum, p) => sum + p.$2)];
    // Respiro entre as fatias. Ele sai da altura disponível da coluna: sem isso, uma coluna no
    // topo da escala com k fatias passaria da altura do gráfico em 1,5 px × (k − 1).
    const gap = 1.5;
    final scale = _niceScale(totals.fold<num>(0, (a, b) => a > b ? a : b));
    final n = stacks.length;
    // Rótulos contados a partir do fim: a coluna mais recente sempre tem o seu.
    bool showLabel(int i) => (n - 1 - i) % labelEvery == 0;
    final axis = TextStyle(fontSize: 10, color: c.muted, fontFamily: mono);

    return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SizedBox(
        width: 26,
        height: height,
        child: Stack(clipBehavior: Clip.none, children: [
          for (final t in scale.ticks)
            Positioned(right: 0, bottom: t / scale.top * height - 6, child: Text('$t', style: axis)),
        ]),
      ),
      const SizedBox(width: 6),
      Expanded(
        child: Column(children: [
          SizedBox(
            height: height,
            child: Stack(children: [
              for (final t in scale.ticks)
                Positioned(left: 0, right: 0, bottom: t / scale.top * height, child: Container(height: 1, color: t == 0 ? c.line : c.lineSoft)),
              Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
                for (var i = 0; i < n; i++)
                  Expanded(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () => onTap(i),
                      child: Container(
                        height: height,
                        margin: const EdgeInsets.symmetric(horizontal: 1),
                        decoration: BoxDecoration(
                          color: selected == i ? c.accentTint : null,
                          borderRadius: const BorderRadius.vertical(top: Radius.circular(4)),
                        ),
                        alignment: Alignment.bottomCenter,
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 30),
                          child: Column(mainAxisSize: MainAxisSize.min, children: [
                            for (final (j, (color, v)) in stacks[i].where((p) => p.$2 > 0).toList().reversed.indexed)
                              Container(
                                height: v / scale.top * math.max(0.0, height - gap * (stacks[i].where((p) => p.$2 > 0).length - 1)),
                                margin: EdgeInsets.only(top: j == 0 ? 0 : gap),
                                decoration: BoxDecoration(
                                  color: color,
                                  borderRadius: j == 0 ? const BorderRadius.vertical(top: Radius.circular(3)) : null,
                                ),
                              ),
                          ]),
                        ),
                      ),
                    ),
                  ),
              ]),
            ]),
          ),
          const SizedBox(height: 4),
          Row(children: [
            for (var i = 0; i < n; i++)
              Expanded(
                child: Text(showLabel(i) ? labels[i] : '', textAlign: TextAlign.center, maxLines: 1, softWrap: false, overflow: TextOverflow.visible, style: axis),
              ),
          ]),
        ]),
      ),
    ]);
  }
}

class RankedRow extends StatelessWidget {
  final Ranked row;
  final int max, total;
  final Color color;
  final bool showDot;
  const RankedRow({super.key, required this.row, required this.max, required this.total, required this.color, required this.showDot});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Row(children: [
      SizedBox(
        width: 112,
        child: Row(children: [
          if (showDot) ...[
            Container(width: 8, height: 8, decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(2))),
            const SizedBox(width: 6),
          ],
          Flexible(
            child: Text(row.name, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: row.isNone ? c.muted : c.text)),
          ),
        ]),
      ),
      const SizedBox(width: 8),
      Expanded(
        child: ClipRRect(
          borderRadius: BorderRadius.circular(99),
          child: Container(
            height: 10,
            color: c.lineSoft,
            alignment: Alignment.centerLeft,
            child: FractionallySizedBox(widthFactor: row.count / max, child: Container(color: color)),
          ),
        ),
      ),
      const SizedBox(width: 8),
      SizedBox(
        width: 74,
        child: Text.rich(
          TextSpan(children: [
            TextSpan(text: percent(row.count, total)),
            TextSpan(text: ' · ${row.count}', style: TextStyle(color: c.muted)),
          ]),
          textAlign: TextAlign.right,
          style: const TextStyle(fontSize: 12, fontFamily: mono),
        ),
      ),
    ]);
  }
}

class GranularityPicker extends StatelessWidget {
  final Granularity value;
  final ValueChanged<Granularity> onChanged;

  const GranularityPicker({super.key, required this.value, required this.onChanged});

  @override
  Widget build(BuildContext context) {
    return SegmentedButton<Granularity>(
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
  }
}
