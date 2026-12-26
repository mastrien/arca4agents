import 'package:flutter/material.dart';

import '../decisions/decision_detail_screen.dart';
import '../decisions/decisions_screen.dart';
import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'open_remote.dart';
import 'reject_suggestion.dart';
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

  Widget _buildSessionsPanel(BuildContext context, List<SessionView> list) {
    final c = context.arca;
    return Panel(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Column(children: [
        for (final (i, s) in list.indexed)
          Container(
            padding: const EdgeInsets.symmetric(vertical: 12),
            decoration: BoxDecoration(border: i == 0 ? null : Border(top: BorderSide(color: c.lineSoft))),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Padding(padding: const EdgeInsets.only(top: 6), child: StatusDot(s.activity)),
              const SizedBox(width: 12),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text.rich(TextSpan(children: [
                    TextSpan(text: s.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
                    TextSpan(
                      text: ' ${s.activityLabel}',
                      style: TextStyle(color: switch (s.activity) { 'working' => c.accent, 'waiting' => c.attention, _ => c.muted }),
                    ),
                  ]), style: const TextStyle(fontSize: 15)),
                  const SizedBox(height: 3),
                  Text(
                    [
                      s.place,
                      if (s.taskId != null && s.taskTitle != null) 'em #${s.taskId} ${s.taskTitle}',
                      s.activity == 'possibly_stopped' ? 'último sinal ${s.lastSeenLabel}' : s.lastSeenLabel,
                    ].join(' · '),
                    style: TextStyle(fontSize: 13, color: c.muted),
                  ),
                  if (s.remoteUrl != null && s.activity != 'ended')
                    TextButton.icon(
                      style: TextButton.styleFrom(padding: EdgeInsets.zero, visualDensity: VisualDensity.compact),
                      onPressed: () => openRemote(context, s.remoteUrl!),
                      icon: const Icon(Icons.open_in_new, size: 15),
                      label: const Text('Abrir no Claude'),
                    ),
                ]),
              ),
            ]),
          ),
      ]),
    );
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
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: InkWell(
                borderRadius: BorderRadius.circular(14),
                onTap: () => Navigator.push(
                  context,
                  MaterialPageRoute(builder: (_) => DecisionsScreen(store: store)),
                ),
                child: Panel(
                  child: Row(
                    children: [
                      Icon(
                        Icons.balance_outlined,
                        color: board.pendingDecisions.isNotEmpty ? c.attention : c.muted,
                        size: 20,
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          'Decisões',
                          style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.text),
                        ),
                      ),
                      if (board.pendingDecisions.isNotEmpty)
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                          decoration: BoxDecoration(
                            color: c.attentionTint,
                            borderRadius: BorderRadius.circular(999),
                          ),
                          child: Text(
                            '${board.pendingDecisions.length} pendente${board.pendingDecisions.length == 1 ? '' : 's'}',
                            style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.attention),
                          ),
                        )
                      else
                        Text('Ver histórico', style: TextStyle(fontSize: 12.5, color: c.muted)),
                      const SizedBox(width: 4),
                      Icon(Icons.chevron_right, color: c.muted),
                    ],
                  ),
                ),
              ),
            ),
            if (pending > 0) ...[
              SectionTitle('Precisa de você · $pending', color: c.attention),
              for (final d in board.pendingDecisions)
                Padding(
                  padding: const EdgeInsets.only(bottom: 10),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(14),
                    onTap: () => Navigator.push(
                      context,
                      MaterialPageRoute(builder: (_) => DecisionDetailScreen(store: store, decisionId: d.id)),
                    ),
                    child: Panel(
                      color: c.attentionTint,
                      border: c.attentionTint,
                      child: Row(
                        children: [
                          Icon(Icons.balance_outlined, color: c.attention, size: 20),
                          const SizedBox(width: 12),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(d.title, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.attention)),
                                const SizedBox(height: 2),
                                Text(
                                  '${d.kind == 'APPROVAL' ? 'Aprovação' : d.allowMultiple ? 'Múltipla escolha' : 'Alternativas'}'
                                  '${d.project != null ? ' · @${d.project}' : ''}'
                                  ' · ${d.createdLabel}',
                                  style: TextStyle(fontSize: 12.5, color: c.attention),
                                ),
                              ],
                            ),
                          ),
                          Icon(Icons.chevron_right, color: c.attention),
                        ],
                      ),
                    ),
                  ),
                ),
              for (final s in waiting)
                Padding(
                  padding: const EdgeInsets.only(bottom: 10),
                  child: Panel(
                    color: c.attentionTint,
                    border: c.attentionTint,
                    child: Row(children: [
                      const StatusDot('waiting'),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                          Text.rich(TextSpan(children: [
                            TextSpan(text: s.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
                            const TextSpan(text: ' está esperando você'),
                          ]), style: TextStyle(fontSize: 15, color: c.attention)),
                          const SizedBox(height: 2),
                          Text('${s.place} · ${s.lastSeenLabel}${s.remoteUrl == null ? ' · responda no PC' : ''}', style: TextStyle(fontSize: 13, color: c.attention)),
                          if (s.remoteUrl != null) ...[
                            const SizedBox(height: 8),
                            FilledButton.tonalIcon(
                              onPressed: () => openRemote(context, s.remoteUrl!),
                              icon: const Icon(Icons.open_in_new, size: 16),
                              label: const Text('Abrir no Claude'),
                            ),
                          ],
                        ]),
                      ),
                    ]),
                  ),
                ),
              for (final s in board.suggestions)
                Padding(
                  padding: const EdgeInsets.only(bottom: 10),
                  child: Panel(
                    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                      Text.rich(TextSpan(children: [
                        TextSpan(text: s.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
                        const TextSpan(text: ' propõe '),
                        TextSpan(text: s.summary, style: const TextStyle(fontWeight: FontWeight.w600)),
                        TextSpan(text: ' #${s.taskId} ${s.taskTitle}'),
                      ]), style: const TextStyle(fontSize: 15, height: 1.4)),
                      if (s.reason != null)
                        Padding(
                          padding: const EdgeInsets.only(top: 6),
                          child: Text('“${s.reason}”', style: TextStyle(fontSize: 14, fontStyle: FontStyle.italic, color: c.text2, height: 1.4)),
                        ),
                      if (s.notes != null) ...[
                        const SizedBox(height: 8),
                        Text('Notas propostas', style: TextStyle(fontSize: 12, color: c.muted)),
                        Text(s.notes!, style: const TextStyle(fontSize: 14, height: 1.4)),
                      ],
                      Padding(padding: const EdgeInsets.only(top: 4), child: Text(s.createdLabel, style: TextStyle(fontSize: 12, color: c.muted))),
                      const SizedBox(height: 10),
                      Row(children: [
                        Expanded(child: OutlinedButton(onPressed: () => rejectSuggestion(context, store, s), child: const Text('Rejeitar'))),
                        const SizedBox(width: 8),
                        Expanded(child: FilledButton(onPressed: () => store.approve(s.id), child: const Text('Aprovar'))),
                      ]),
                    ]),
                  ),
                ),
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
              _buildSessionsPanel(context, recent),
            if (_showOlder && older.isNotEmpty) ...[
              const SizedBox(height: 12),
              const SectionTitle('Há 7 dias ou mais'),
              _buildSessionsPanel(context, older),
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
