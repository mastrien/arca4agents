// Tela de gráficos: a mesma do app desktop (apps/desktop/src/stats/), em uma coluna.
// Tudo é calculado aqui a partir do histórico, das fotos diárias de estante/carrinho e do board
// sem filtro. No celular não há hover: tocar numa coluna mostra os números dela.

import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'agent_time_panel.dart';
import 'periods.dart';
import 'projects_panel.dart';
import 'series.dart';
import 'stats_data.dart';
import 'summary_panels.dart';
import 'timeline_panel.dart';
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

  /// Tocar de novo na coluna escolhida desfaz a escolha.
  int? _toggled(int? current, int tapped) => current == tapped ? null : tapped;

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
                return _panels(data);
              },
            ),
          ),
        ]),
      ),
    );
  }

  Widget _panels(StatsData data) {
    return ListView(padding: const EdgeInsets.fromLTRB(16, 4, 16, 28), children: [
      StatTiles(data: data),
      const SizedBox(height: 14),
      UsagePanel(store: widget.store),
      const SizedBox(height: 14),
      AgentTimePanel(store: widget.store),
      const SizedBox(height: 14),
      TimelinePanel(
        buckets: data.timeline,
        trackedSince: data.trackedSince,
        granularity: _granularity,
        visible: _visible,
        selectedBucket: _selectedBucket,
        onGranularity: (g) => setState(() {
          _granularity = g;
          _selectedBucket = null;
        }),
        onToggle: (s) => setState(() => _visible[s] = !_visible[s]!),
        onBucket: (i) => setState(() => _selectedBucket = _toggled(_selectedBucket, i)),
      ),
      const SizedBox(height: 12),
      ProjectsPanel(
        chart: data.projectChart,
        granularity: _projectGranularity,
        hidden: _hiddenProjects,
        selectedBucket: _selectedProjectBucket,
        onGranularity: (g) => setState(() {
          _projectGranularity = g;
          _selectedProjectBucket = null;
        }),
        onToggle: (key) => setState(() => _hiddenProjects.contains(key) ? _hiddenProjects.remove(key) : _hiddenProjects.add(key)),
        onBucket: (i) => setState(() => _selectedProjectBucket = _toggled(_selectedProjectBucket, i)),
      ),
      const SizedBox(height: 12),
      WeekdayPanel(
        counts: data.byWeekday,
        selected: _selectedWeekday,
        onWeekday: (i) => setState(() => _selectedWeekday = _toggled(_selectedWeekday, i)),
      ),
      const SizedBox(height: 12),
      RankedPanel(title: 'Carrinho por projeto', hint: '${data.cartTotal}', rows: data.cartByProject, total: data.cartTotal, empty: 'Carrinho vazio.'),
      const SizedBox(height: 12),
      RankedPanel(title: 'Estante por projeto', hint: '${data.shelfTotal}', rows: data.shelfByProject, total: data.shelfTotal, empty: 'Estante vazia.'),
      const SizedBox(height: 12),
      RankedPanel(title: 'Concluídas por projeto', hint: 'desde o início', rows: data.doneByProject, total: data.total, empty: 'Nada concluído ainda.'),
      const SizedBox(height: 12),
      RankedPanel(title: 'Concluídas por autor da tarefa', hint: 'quem criou', rows: data.doneByAuthor, total: data.total, empty: 'Nada concluído ainda.', neutral: true),
    ]);
  }
}
