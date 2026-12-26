import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'attention_cards.dart';
import 'sessions_panel.dart';
import 'task_picker_screen.dart';

class AgentsScreen extends StatefulWidget {
  final ArcaStore store;
  final Board board;
  const AgentsScreen({super.key, required this.store, required this.board});

  @override
  State<AgentsScreen> createState() => _AgentsScreenState();
}

class _AgentsScreenState extends State<AgentsScreen> {
  bool _showOlder = false;

  @override
  void didUpdateWidget(covariant AgentsScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_showOlder && widget.board.sessions.every((s) => s.isRecent)) {
      _showOlder = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final store = widget.store;
    final board = widget.board;
    final recent = board.sessions.where((s) => s.isRecent).toList();
    final older = board.sessions.where((s) => !s.isRecent).toList();
    final visible = _showOlder ? board.sessions : recent;
    final waiting = visible.where((s) => s.activity == 'waiting').toList();
    final pending = waiting.length + board.suggestions.length + board.pendingDecisions.length;

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      // "Passar tarefas" fica no cabeçalho: no fim da lista, depois das sessões, ninguém o achava.
      ScreenHeader(
        'Agentes',
        trailing: FilledButton.tonalIcon(
          onPressed: board.cart.isEmpty && board.shelf.isEmpty
              ? null
              : () => Navigator.push(context, MaterialPageRoute(builder: (_) => TaskPickerScreen(board: board))),
          icon: const Icon(Icons.checklist, size: 18),
          label: const Text('Passar tarefas'),
        ),
      ),
      Expanded(
        child: RefreshIndicator(
          onRefresh: () => store.peers.isEmpty ? store.reload() : store.sync(),
          child: ListView(padding: const EdgeInsets.fromLTRB(16, 4, 16, 24), children: [
            if (store.lastSyncMessage != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Text(store.lastSyncMessage!, style: TextStyle(fontSize: 12, color: c.muted)),
              ),
            DecisionsLink(store: store, pending: board.pendingDecisions.length),
            if (pending > 0) ...[
              SectionTitle('Precisa de você · $pending', color: c.attention),
              for (final d in board.pendingDecisions)
                DecisionCard(store: store, decision: d),
              for (final s in waiting)
                WaitingCard(session: s),
              for (final s in board.suggestions)
                SuggestionCard(store: store, suggestion: s),
              const SizedBox(height: 8),
            ],
            const SectionTitle('Sessões'),
            if (recent.isEmpty)
              Panel(
                child: Text(
                  older.isNotEmpty ? 'Nenhuma sessão nos últimos 7 dias.' : 'Nenhuma sessão nos últimos minutos.',
                  style: TextStyle(color: c.muted),
                ),
              )
            else
              SessionsPanel(sessions: recent),
            if (_showOlder && older.isNotEmpty) ...[
              const SizedBox(height: 12),
              const SectionTitle('Há 7 dias ou mais'),
              SessionsPanel(sessions: older),
            ],
            if (older.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: OutlinedButton(
                    onPressed: () => setState(() => _showOlder = !_showOlder),
                    child: Text(_showOlder ? 'Ver menos' : 'Ver mais (${older.length})'),
                  ),
                ),
              ),
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text('O celular vê as sessões do PC a cada sincronização.', style: TextStyle(fontSize: 12, color: c.muted)),
            ),
          ]),
        ),
      ),
    ]);
  }
}
