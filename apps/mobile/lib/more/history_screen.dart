import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';

void openHistory(BuildContext context, ArcaStore store) {
  Navigator.push(context, MaterialPageRoute(builder: (_) => HistoryScreen(store: store)));
}

/// Notas de uma tarefa arquivada, recolhidas até o toque.
class _HistoryNotes extends StatefulWidget {
  final String text;
  const _HistoryNotes(this.text, {super.key});

  @override
  State<_HistoryNotes> createState() => _HistoryNotesState();
}

class _HistoryNotesState extends State<_HistoryNotes> {
  bool _open = false;

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        TextButton(onPressed: () => setState(() => _open = !_open), child: Text(_open ? 'Esconder notas' : 'Ver notas')),
        if (_open) Text(widget.text, style: const TextStyle(fontSize: 14, height: 1.4)),
      ]);
}

class HistoryScreen extends StatefulWidget {
  final ArcaStore store;
  const HistoryScreen({super.key, required this.store});

  @override
  State<HistoryScreen> createState() => _HistoryScreenState();
}

class _HistoryScreenState extends State<HistoryScreen> {
  static const _pageSize = 20;
  late final Future<List<HistoryView>> _items = widget.store.history();
  int _page = 0;

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Scaffold(
      body: SafeArea(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          const ScreenHeader('Histórico', back: true),
          Expanded(
            child: FutureBuilder<List<HistoryView>>(
              future: _items,
              builder: (context, snap) {
                if (!snap.hasData) return const Center(child: CircularProgressIndicator());
                final items = snap.data!;
                if (items.isEmpty) return Center(child: Text('Nada concluído ainda.', style: TextStyle(color: c.muted)));
                final pages = (items.length / _pageSize).ceil();
                final page = _page.clamp(0, pages - 1);
                final shown = items.skip(page * _pageSize).take(_pageSize).toList();
                return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  Expanded(
                    child: ListView.builder(
                      // A chave por página volta a lista para o topo ao trocar de página.
                      key: PageStorageKey('history-$page'),
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                      itemCount: shown.length,
                      itemBuilder: (_, i) {
                        final h = shown[i];
                        final date = h.date.substring(0, 10).split('-').reversed.join('/');
                        return Container(
                          padding: const EdgeInsets.symmetric(vertical: 12),
                          decoration: BoxDecoration(border: Border(bottom: BorderSide(color: c.line))),
                          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                            Text(h.title, style: const TextStyle(fontSize: 15)),
                            const SizedBox(height: 5),
                            Wrap(spacing: 8, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
                              Text(date, style: TextStyle(fontSize: 12, color: c.muted, fontFamily: mono)),
                              if (h.project != null) ProjectPill(h.project!),
                              if (h.daily) Text('diária', style: TextStyle(fontSize: 12, color: c.muted)),
                              if (h.agent != null) AgentChip(h.agent!),
                            ]),
                            if (h.notes != null) _HistoryNotes(h.notes!, key: ValueKey(h.date + h.title)),
                          ]),
                        );
                      },
                    ),
                  ),
                  if (pages > 1)
                    Container(
                      padding: const EdgeInsets.fromLTRB(8, 6, 8, 6),
                      decoration: BoxDecoration(color: c.surface, border: Border(top: BorderSide(color: c.line))),
                      child: Row(children: [
                        IconButton(tooltip: 'Primeira página', onPressed: page > 0 ? () => setState(() => _page = 0) : null, icon: const Icon(Icons.first_page)),
                        IconButton(tooltip: 'Anterior', onPressed: page > 0 ? () => setState(() => _page = page - 1) : null, icon: const Icon(Icons.chevron_left)),
                        Expanded(
                          child: Text(
                            '${page * _pageSize + 1}–${(page + 1) * _pageSize > items.length ? items.length : (page + 1) * _pageSize} de ${items.length}',
                            textAlign: TextAlign.center,
                            style: TextStyle(fontSize: 13, color: c.muted, fontFamily: mono),
                          ),
                        ),
                        IconButton(tooltip: 'Próxima', onPressed: page < pages - 1 ? () => setState(() => _page = page + 1) : null, icon: const Icon(Icons.chevron_right)),
                        IconButton(tooltip: 'Última página', onPressed: page < pages - 1 ? () => setState(() => _page = pages - 1) : null, icon: const Icon(Icons.last_page)),
                      ]),
                    ),
                ]);
              },
            ),
          ),
        ]),
      ),
    );
  }
}
