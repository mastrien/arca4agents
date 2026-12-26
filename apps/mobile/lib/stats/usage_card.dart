import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../theme.dart';
import '../ui/dates.dart';
import 'usage_panel.dart';
import 'usage_series.dart';

const _high = 80.0; // a partir daqui o card avisa que está perto do limite

class UsageCard extends StatefulWidget {
  final UsageSeries series;
  final DateTime from, now;
  final Range range;
  const UsageCard({super.key, required this.series, required this.from, required this.now, required this.range});

  @override
  State<UsageCard> createState() => _UsageCardState();
}

class _UsageCardState extends State<UsageCard> {
  double? _touch; // fração 0-1 do eixo x tocada

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final s = widget.series;
    final now = widget.now, from = widget.from;
    final reset = s.latest.resetsAt == null ? null : parseTime(s.latest.resetsAt!);
    final resetPassed = reset != null && !reset.isAfter(now);
    // Depois da virada a cota está em 0 até a próxima leitura.
    final current = resetPassed ? 0.0 : s.latest.usedPercent;
    final high = current >= _high;
    final read = parseTime(s.latest.sampledAt);
    final span = now.difference(from);
    final touchT = _touch == null ? null : from.add(span * _touch!);
    final touchV = touchT == null ? null : valueAt(s.points, touchT);
    final mid = from.add(span ~/ 2);
    final axis = TextStyle(fontSize: 10, color: c.muted, fontFamily: mono);

    return Container(
      padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
      decoration: BoxDecoration(
        border: Border.all(color: c.line),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Expanded(child: Text(s.title, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.muted))),
          // Estado reservado: cor de atenção sempre com ícone e texto.
          if (high) Text('▲ perto do limite', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: c.attention)),
        ]),
        Row(crossAxisAlignment: CrossAxisAlignment.baseline, textBaseline: TextBaseline.alphabetic, children: [
          Text('${current.round()}%', style: const TextStyle(fontSize: 26, fontWeight: FontWeight.w600, height: 1.2, fontFeatures: [FontFeature.tabularFigures()])),
          const SizedBox(width: 10),
          Flexible(
            child: Text(
              reset == null ? '' : (resetPassed ? 'zerou às ${hhmm(reset)}' : 'zera em ${durationLabel(reset.difference(now))}'),
              style: TextStyle(fontSize: 12, color: c.muted),
            ),
          ),
        ]),
        const SizedBox(height: 6),
        ClipRRect(
          borderRadius: BorderRadius.circular(3),
          child: Container(
            height: 6,
            color: c.lineSoft,
            alignment: Alignment.centerLeft,
            child: FractionallySizedBox(widthFactor: (current / 100).clamp(0, 1), child: Container(color: high ? c.attentionDot : c.accent)),
          ),
        ),
        const SizedBox(height: 10),
        // Valor do ponto tocado, com altura fixa para o gráfico não pular.
        SizedBox(
          height: 18,
          child: Text(
            touchT == null ? 'Toque no gráfico para ver o valor.' : '${dayLabel(touchT)} ${hhmm(touchT)}: ${touchV == null ? 'sem leitura' : '${touchV.round()}%'}',
            style: TextStyle(fontSize: 12, color: touchT == null ? c.muted : c.text),
          ),
        ),
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(
            width: 24,
            height: 90,
            child: Stack(clipBehavior: Clip.none, children: [
              for (final t in const [0, 50, 100]) Positioned(right: 0, bottom: t / 100 * 90 - 6, child: Text('$t', style: axis)),
            ]),
          ),
          const SizedBox(width: 6),
          Expanded(
            child: Column(children: [
              LayoutBuilder(builder: (context, box) {
                void touch(Offset p) => setState(() => _touch = (p.dx / box.maxWidth).clamp(0.0, 1.0));
                return GestureDetector(
                  key: ValueKey('usage-chart-${s.title}'),
                  behavior: HitTestBehavior.opaque,
                  onTapDown: (d) => touch(d.localPosition),
                  onHorizontalDragUpdate: (d) => touch(d.localPosition),
                  child: SizedBox(
                    height: 90,
                    width: double.infinity,
                    child: CustomPaint(
                      painter: _StepPainter(
                        points: s.points,
                        from: from,
                        now: now,
                        touch: _touch,
                        line: c.accent,
                        grid: c.line,
                        base: c.muted,
                        ring: c.surface,
                      ),
                    ),
                  ),
                );
              }),
              const SizedBox(height: 4),
              Row(children: [
                Text(widget.range == Range.day ? hhmm(from) : ddmm(from), style: axis),
                const Spacer(),
                Text(widget.range == Range.day ? hhmm(mid) : ddmm(mid), style: axis),
                const Spacer(),
                Text('agora', style: axis),
              ]),
            ]),
          ),
        ]),
        const SizedBox(height: 6),
        Text('lido há ${durationLabel(now.difference(read))}', style: TextStyle(fontSize: 12, color: c.muted)),
      ]),
    );
  }
}

class _StepPainter extends CustomPainter {
  final List<UsagePoint> points;
  final DateTime from, now;
  final double? touch;
  final Color line, grid, base, ring;

  _StepPainter({required this.points, required this.from, required this.now, required this.touch, required this.line, required this.grid, required this.base, required this.ring});

  @override
  void paint(Canvas canvas, Size size) {
    final span = now.difference(from).inMilliseconds.toDouble();
    double x(DateTime t) => t.difference(from).inMilliseconds / span * size.width;
    double y(double v) => size.height - (v.clamp(0, 100) / 100) * size.height;

    final gridPaint = Paint()
      ..color = grid
      ..strokeWidth = 1;
    for (final v in [50.0, _high]) {
      // Tracejado recessivo.
      for (var dx = 0.0; dx < size.width; dx += 6) {
        canvas.drawLine(Offset(dx, y(v)), Offset(math.min(dx + 3, size.width), y(v)), gridPaint);
      }
    }
    canvas.drawLine(Offset(0, size.height), Offset(size.width, size.height), Paint()
      ..color = base.withValues(alpha: 0.5)
      ..strokeWidth = 1);

    // Começa no valor de antes do período (se houver) e vai em degraus até agora.
    final start = valueAt(points, from);
    final steps = <UsagePoint>[
      if (start != null) UsagePoint(from, start),
      ...points.where((p) => p.t.isAfter(from) && !p.t.isAfter(now)),
    ];
    if (steps.isNotEmpty) {
      final path = Path()..moveTo(x(steps.first.t), y(steps.first.v));
      var lastY = y(steps.first.v);
      for (final p in steps.skip(1)) {
        path
          ..lineTo(x(p.t), lastY)
          ..lineTo(x(p.t), y(p.v));
        lastY = y(p.v);
      }
      path.lineTo(size.width, y(steps.last.v));
      final area = Path.from(path)
        ..lineTo(size.width, size.height)
        ..lineTo(x(steps.first.t), size.height)
        ..close();
      canvas.drawPath(area, Paint()..color = line.withValues(alpha: 0.12));
      canvas.drawPath(path, Paint()
        ..color = line
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..strokeJoin = StrokeJoin.round);
    }

    if (touch != null) {
      final tx = touch! * size.width;
      canvas.drawLine(Offset(tx, 0), Offset(tx, size.height), Paint()
        ..color = base
        ..strokeWidth = 1);
      final v = valueAt(points, from.add(Duration(milliseconds: (span * touch!).round())));
      if (v != null) {
        canvas.drawCircle(Offset(tx, y(v)), 6, Paint()..color = ring);
        canvas.drawCircle(Offset(tx, y(v)), 4, Paint()..color = line);
      }
    }
  }

  @override
  bool shouldRepaint(_StepPainter old) => old.points != points || old.from != from || old.touch != touch || old.line != line;
}
