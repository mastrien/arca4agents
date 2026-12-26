import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'badges.dart';
import 'decision_detail_screen.dart';

/// Lista de decisões com filtros de estado (`Pendentes`, `Resolvidas`, `Todas`) e projeto.
class DecisionsScreen extends StatefulWidget {
  final ArcaStore store;

  const DecisionsScreen({super.key, required this.store});

  @override
  State<DecisionsScreen> createState() => _DecisionsScreenState();
}

class _DecisionsScreenState extends State<DecisionsScreen> {
  String _filter = 'pending'; // 'pending' | 'resolved' | 'all'
  String? _project;
  List<DecisionSummaryView> _items = const [];
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final list = await widget.store.listDecisions(project: _project, includeAll: _filter != 'pending');
      if (!mounted) return;
      setState(() {
        _items = list;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  List<DecisionSummaryView> get _visible {
    if (_filter == 'pending') return _items.where((d) => d.state == 'PENDING').toList();
    if (_filter == 'resolved') return _items.where((d) => d.state != 'PENDING').toList();
    return _items;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final projects = widget.store.board?.projects.where((p) => !p.muted || p.name == _project).toList() ?? const [];
    final items = _visible;

    return Scaffold(
      appBar: AppBar(title: const Text('Decisões')),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 6),
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  for (final entry in const [
                    ('pending', 'Pendentes'),
                    ('resolved', 'Resolvidas'),
                    ('all', 'Todas'),
                  ]) ...[
                    ChoiceChip(
                      label: Text(entry.$2),
                      selected: _filter == entry.$1,
                      onSelected: (_) {
                        setState(() => _filter = entry.$1);
                        _load();
                      },
                    ),
                    const SizedBox(width: 8),
                  ],
                  if (projects.isNotEmpty)
                    DropdownButton<String?>(
                      value: _project,
                      underline: const SizedBox.shrink(),
                      hint: const Text('Projeto'),
                      items: [
                        const DropdownMenuItem<String?>(value: null, child: Text('Todos os projetos')),
                        for (final p in projects) DropdownMenuItem<String?>(value: p.name, child: Text(p.name)),
                      ],
                      onChanged: (value) {
                        setState(() => _project = value);
                        _load();
                      },
                    ),
                ],
              ),
            ),
          ),
          Expanded(
            child: _loading
                ? const Center(child: CircularProgressIndicator())
                : _error != null
                    ? Center(child: Padding(padding: const EdgeInsets.all(24), child: Text(_error!, style: TextStyle(color: c.attention))))
                    : items.isEmpty
                        ? Center(
                            child: Padding(
                              padding: const EdgeInsets.all(24),
                              child: Text(
                                _filter == 'pending'
                                    ? 'Nenhuma decisão pendente.'
                                    : 'Nenhuma decisão encontrada para este filtro.',
                                style: TextStyle(color: c.muted),
                              ),
                            ),
                          )
                        : RefreshIndicator(
                            onRefresh: _load,
                            child: ListView.separated(
                              padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
                              itemCount: items.length,
                              separatorBuilder: (_, _) => const SizedBox(height: 10),
                              itemBuilder: (ctx, i) {
                                final item = items[i];
                                return InkWell(
                                  borderRadius: BorderRadius.circular(14),
                                  onTap: () async {
                                    await Navigator.of(ctx).push(MaterialPageRoute<void>(
                                      builder: (_) => DecisionDetailScreen(store: widget.store, decisionId: item.id),
                                    ));
                                    if (mounted) _load();
                                  },
                                  child: Panel(
                                    child: Column(
                                      crossAxisAlignment: CrossAxisAlignment.start,
                                      children: [
                                        Row(
                                          children: [
                                            StateBadge(state: item.state),
                                            const SizedBox(width: 8),
                                            Expanded(
                                              child: Text(
                                                item.createdLabel,
                                                textAlign: TextAlign.right,
                                                style: TextStyle(fontSize: 12, color: c.muted),
                                              ),
                                            ),
                                          ],
                                        ),
                                        const SizedBox(height: 8),
                                        Text(item.title, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
                                        const SizedBox(height: 8),
                                        Wrap(
                                          spacing: 6,
                                          runSpacing: 6,
                                          children: [
                                            KindBadge(
                                              text: item.kind == 'APPROVAL'
                                                  ? 'Aprovação'
                                                  : item.allowMultiple
                                                      ? 'Múltipla'
                                                      : 'Alternativas',
                                              color: c.text2,
                                              background: c.recessed,
                                            ),
                                            if (item.project != null)
                                              KindBadge(text: '@${item.project}', color: c.text2, background: c.recessed),
                                            if (item.hasMermaid)
                                              KindBadge(text: 'Mermaid', color: c.agent, background: c.agentTint),
                                            if (item.hasImage)
                                              KindBadge(text: 'Imagem', color: c.attention, background: c.attentionTint),
                                          ],
                                        ),
                                      ],
                                    ),
                                  ),
                                );
                              },
                            ),
                          ),
          ),
        ],
      ),
    );
  }
}
