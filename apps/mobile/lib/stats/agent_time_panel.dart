import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import '../ui/dates.dart';
import 'chart_parts.dart';
import 'periods.dart';
import 'series.dart';

/// Horas de trabalho e de espera dos agentes por semana, vindas do PC pela sincronização.
class AgentTimePanel extends StatefulWidget {
  final ArcaStore store;
  const AgentTimePanel({super.key, required this.store});

  @override
  State<AgentTimePanel> createState() => _AgentTimePanelState();
}

class _AgentTimePanelState extends State<AgentTimePanel> {
  late final Future<AgentTime> _load = widget.store.agentTime();
  String? _project; // null: todos
  int? _week;

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      child: FutureBuilder(
        future: _load,
        builder: (context, snap) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          const Text('Tempo dos agentes', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
          const SizedBox(height: 10),
          if (snap.hasError)
            Text('${snap.error}', style: TextStyle(fontSize: 13, color: c.attention))
          else if (!snap.hasData)
            Text('Carregando…', style: TextStyle(fontSize: 13, color: c.muted))
          else if (snap.data!.since == null)
            Text('Nenhum período recebido ainda. O PC registra quando os agentes trabalham e manda na sincronização.',
                style: TextStyle(fontSize: 13, color: c.muted, height: 1.35))
          else
            ..._content(context, snap.data!),
        ]),
      ),
    );
  }

  List<Widget> _content(BuildContext context, AgentTime time) {
    final c = context.arca;
    final worked = seriesColor(context, StatusSeries.done), waited = seriesColor(context, StatusSeries.cart);
    final series = time.projects.where((p) => p.label == _project).firstOrNull ?? time.all;
    final cell = _week == null ? series.total : series.weeks[_week!];
    final monday = _week == null ? null : parseDay(time.weeks[_week!]);
    Widget fact(String label, String value, [Color? color]) => Padding(
          padding: const EdgeInsets.only(top: 4),
          child: Row(children: [
            if (color != null) ...[Swatch(color), const SizedBox(width: 6)],
            Expanded(child: Text(label, style: const TextStyle(fontSize: 13))),
            Text(value, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600, fontFeatures: [FontFeature.tabularFigures()])),
          ]),
        );
    return [
      Wrap(spacing: 6, runSpacing: 6, children: [
        for (final p in [time.all, ...time.projects])
          ChoiceChip(
            label: Text(p.label, overflow: TextOverflow.ellipsis),
            selected: p == series,
            showCheckmark: false,
            visualDensity: VisualDensity.compact,
            onSelected: (_) => setState(() => _project = p == time.all ? null : p.label),
          ),
      ]),
      const SizedBox(height: 10),
      Text(
        monday == null ? 'Últimas ${time.weeks.length} semanas. Toque numa coluna para ver só ela.' : 'Semana de ${ddmm(monday)} a ${ddmm(addDays(monday, 6))}',
        style: TextStyle(fontSize: 12, color: c.muted),
      ),
      fact('Trabalhando', cell.workedLabel, worked),
      fact('Esperando você', cell.waitedLabel, waited),
      fact('Resposta (mediana)', cell.medianWaitLabel ?? '—'),
      fact('Decisões respondidas', '${cell.decisions}'),
      const SizedBox(height: 12),
      BarChart(
        stacks: [for (final w in series.weeks) [(worked, w.workedHours), (waited, w.waitedHours)]],
        labels: [for (final w in time.weeks) ddmm(parseDay(w))],
        labelEvery: labelEvery(Granularity.week),
        selected: _week,
        onTap: (i) => setState(() => _week = _week == i ? null : i),
      ),
      const SizedBox(height: 10),
      Text(
        'Em horas, registrado no PC desde ${time.since!.split('-').reversed.join('/')}. São horas de agente: dois agentes ao mesmo tempo '
        'somam. Cada espera conta no máximo 2 horas no total; a mediana usa o tempo inteiro.',
        style: TextStyle(fontSize: 12, color: c.muted, height: 1.35),
      ),
    ];
  }
}
