// Cota de uso dos agentes: a mesma seção do desktop (apps/desktop/src/stats/Usage.tsx), em uma coluna.
// As leituras são feitas no PC (statusline do Claude Code, app-server do Codex, `agy usage` do
// Antigravity) e chegam pela sincronização. Um card por janela de limite: valor atual, quando zera
// e a linha em degraus. No celular não há hover: tocar ou arrastar no gráfico mostra o valor
// naquele instante.

import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'usage_card.dart';
import 'usage_series.dart';

enum Range { day, week, month }

const _rangeHours = {Range.day: 24, Range.week: 24 * 7, Range.month: 24 * 30};

/// Painel "Cota dos agentes" da tela de gráficos.
class UsagePanel extends StatefulWidget {
  final ArcaStore store;
  const UsagePanel({super.key, required this.store});

  @override
  State<UsagePanel> createState() => _UsagePanelState();
}

class _UsagePanelState extends State<UsagePanel> {
  late final Future<List<UsageSample>> _load = widget.store.usageSamples(30);
  final DateTime _now = DateTime.now();
  Range _range = Range.week;
  List<String> _hidden = const [];
  bool _choosing = false;

  @override
  void initState() {
    super.initState();
    widget.store.usageHidden().then((h) {
      if (mounted) setState(() => _hidden = h);
    }).catchError((_) {});
  }

  void _toggle(String key) {
    final next = _hidden.contains(key) ? _hidden.where((k) => k != key).toList() : [..._hidden, key];
    setState(() => _hidden = next);
    widget.store.setUsageHidden(next).then((saved) {
      if (mounted) setState(() => _hidden = saved);
    }).catchError((_) {});
  }

  /// Agentes ocultos por inteiro que não têm leituras no período. O app para de ler um agente
  /// oculto, então ele some das leituras; sem esta lista não haveria como mostrá-lo de novo.
  List<String> _hiddenWithoutSeries(List<UsageSeries> series) =>
      _hidden.where((k) => !k.contains('|') && !series.any((s) => s.agent == k)).toList();

  Widget _chooser(BuildContext context, List<UsageSeries> series) {
    final c = context.arca;
    final agents = <String, List<UsageSeries>>{};
    for (final s in series) {
      agents.putIfAbsent(s.agent, () => []).add(s);
    }
    for (final agent in _hiddenWithoutSeries(series)) {
      agents[agent] = [];
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const SizedBox(height: 10),
      Text('Desmarque o que não quer ver neste aparelho.', style: TextStyle(fontSize: 12, color: c.muted)),
      for (final MapEntry(key: agent, value: list) in agents.entries) ...[
        CheckboxListTile(
          contentPadding: EdgeInsets.zero,
          dense: true,
          controlAffinity: ListTileControlAffinity.leading,
          title: Text(agentNames[agent] ?? agent, style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
          subtitle: list.isEmpty ? Text('sem leituras recentes', style: TextStyle(fontSize: 12, color: c.muted)) : null,
          value: !_hidden.contains(agent),
          onChanged: (_) => _toggle(agent),
        ),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final s in list)
            FilterChip(
              label: Text(windowLabel(s.latest.windowKey, s.latest.windowMinutes)),
              selected: !isUsageHidden(_hidden, s.agent, s.latest.windowKey),
              onSelected: _hidden.contains(agent) ? null : (_) => _toggle('${s.agent}|${s.latest.windowKey}'),
            ),
        ]),
      ],
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      child: FutureBuilder(
        future: _load,
        builder: (context, snap) {
          final header = [
            const Text('Cota dos agentes', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
            const SizedBox(height: 2),
            Text('percentual usado de cada janela de limite, lido no PC', style: TextStyle(fontSize: 12, color: c.muted)),
          ];
          if (snap.hasError) {
            return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              ...header,
              const SizedBox(height: 8),
              Text('${snap.error}', style: TextStyle(color: c.attention)),
            ]);
          }
          if (!snap.hasData) {
            return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              ...header,
              const Padding(padding: EdgeInsets.all(16), child: Center(child: CircularProgressIndicator())),
            ]);
          }
          final series = buildSeries(snap.data!, _now);
          final visible = series.where((s) => !isUsageHidden(_hidden, s.agent, s.latest.windowKey)).toList();
          final hiddenCount = series.length - visible.length + _hiddenWithoutSeries(series).length;
          final from = _now.subtract(Duration(hours: _rangeHours[_range]!));
          return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            ...header,
            if (series.isNotEmpty || _hidden.isNotEmpty)
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  style: TextButton.styleFrom(padding: EdgeInsets.zero, visualDensity: VisualDensity.compact),
                  onPressed: () => setState(() => _choosing = !_choosing),
                  icon: Icon(_choosing ? Icons.check : Icons.visibility_outlined, size: 16),
                  label: Text(_choosing
                      ? 'Pronto'
                      : hiddenCount > 0
                          ? 'Escolher cotas · $hiddenCount oculta${hiddenCount > 1 ? 's' : ''}'
                          : 'Escolher cotas'),
                ),
              ),
            // Material próprio: o fundo do Panel esconderia o toque das linhas.
            if (_choosing) Material(type: MaterialType.transparency, child: _chooser(context, series)),
            const SizedBox(height: 10),
            if (series.isEmpty)
              Text('Nenhuma leitura ainda. Elas chegam do PC na sincronização.', style: TextStyle(color: c.muted))
            else if (visible.isEmpty)
              Text('Todas as cotas estão ocultas.', style: TextStyle(color: c.muted))
            else ...[
              SegmentedButton<Range>(
                showSelectedIcon: false,
                style: const ButtonStyle(visualDensity: VisualDensity.compact),
                segments: const [
                  ButtonSegment(value: Range.day, label: Text('24 h')),
                  ButtonSegment(value: Range.week, label: Text('7 dias')),
                  ButtonSegment(value: Range.month, label: Text('30 dias')),
                ],
                selected: {_range},
                onSelectionChanged: (s) => setState(() => _range = s.first),
              ),
              for (final s in visible) ...[
                const SizedBox(height: 12),
                UsageCard(series: s, from: from, now: _now, range: _range),
              ],
            ],
          ]);
        },
      ),
    );
  }
}
