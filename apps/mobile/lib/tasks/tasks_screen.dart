import 'package:flutter/material.dart';

import '../dates/upcoming_strip.dart';
import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/arca_mark.dart';
import 'board_actions.dart';
import 'review_screen.dart';
import 'task_card.dart';

class TasksScreen extends StatelessWidget {
  final ArcaStore store;
  final Board board;
  final String list;
  final ValueChanged<String> onList;
  final VoidCallback onAttention;
  final VoidCallback onOpenDates;

  const TasksScreen({
    super.key,
    required this.store,
    required this.board,
    required this.list,
    required this.onList,
    required this.onAttention,
    required this.onOpenDates,
  });

  @override
  Widget build(BuildContext context) {
    final waiting = board.sessions.where((s) => s.activity == 'waiting' && s.isRecent).toList();

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _Header(store: store, board: board),
      if (waiting.isNotEmpty)
        _WaitingBanner(waiting: waiting, onTap: onAttention),
      if (board.upcomingSoon.isNotEmpty)
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
          child: UpcomingStrip(items: board.upcomingSoon, onTap: onOpenDates),
        ),
      if (board.reviewCount > 0)
        _ReviewNotice(store: store, count: board.reviewCount),
      _ListTabs(board: board, list: list, onList: onList),
      Expanded(
        child: _TaskList(store: store, tasks: board.tasks(list), list: list),
      ),
    ]);
  }
}

class _Header extends StatelessWidget {
  final ArcaStore store;
  final Board board;

  const _Header({required this.store, required this.board});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 10, 6, 10),
      child: Row(children: [
        const ArcaMark(),
        const SizedBox(width: 8),
        Text.rich(
          TextSpan(children: [
            const TextSpan(text: 'Arca'),
            TextSpan(text: '4agents', style: TextStyle(color: c.accent)),
          ]),
          style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w700),
        ),
        const Spacer(),
        ProjectFilter(store: store, board: board),
        SyncButton(store: store),
      ]),
    );
  }
}

class _WaitingBanner extends StatelessWidget {
  final List<SessionView> waiting;
  final VoidCallback onTap;

  const _WaitingBanner({required this.waiting, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
      child: Material(
        color: c.attentionTint,
        borderRadius: BorderRadius.circular(12),
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(12, 12, 8, 12),
            child: Row(children: [
              Container(width: 9, height: 9, decoration: BoxDecoration(shape: BoxShape.circle, color: c.attentionDot)),
              const SizedBox(width: 10),
              Expanded(
                child: Text.rich(
                  TextSpan(children: [
                    TextSpan(text: waiting.first.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
                    TextSpan(text: waiting.length == 1 ? ' está esperando você' : ' e mais ${waiting.length - 1} esperando você'),
                    if (waiting.length == 1 && waiting.first.project != null) TextSpan(text: ' em ${waiting.first.project}'),
                  ]),
                  style: TextStyle(fontSize: 13, color: c.attention),
                ),
              ),
              Icon(Icons.chevron_right, size: 18, color: c.attention),
            ]),
          ),
        ),
      ),
    );
  }
}

class _ReviewNotice extends StatelessWidget {
  final ArcaStore store;
  final int count;

  const _ReviewNotice({required this.store, required this.count});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 0, 8, 4),
      child: Row(children: [
        Expanded(
          child: Text(
            count == 1 ? '1 tarefa parada na estante' : '$count tarefas paradas na estante',
            style: TextStyle(fontSize: 13, color: c.muted),
          ),
        ),
        TextButton(onPressed: () => openReview(context, store), child: const Text('Rever')),
      ]),
    );
  }
}

class _ListTabs extends StatelessWidget {
  final Board board;
  final String list;
  final ValueChanged<String> onList;

  const _ListTabs({required this.board, required this.list, required this.onList});

  static const _lists = [('SHELF', 'Estante'), ('CART', 'Carrinho'), ('DONE', 'Feito')];

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16),
      child: Container(
        padding: const EdgeInsets.all(4),
        decoration: BoxDecoration(color: c.recessed, borderRadius: BorderRadius.circular(12)),
        child: Row(children: [
          for (final (status, label) in _lists)
            Expanded(
              child: Semantics(
                selected: list == status,
                button: true,
                child: GestureDetector(
                  onTap: () => onList(status),
                  child: AnimatedContainer(
                    duration: const Duration(milliseconds: 150),
                    height: 40,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: list == status ? c.surface : Colors.transparent,
                      borderRadius: BorderRadius.circular(9),
                      boxShadow: list == status ? [BoxShadow(color: Colors.black.withValues(alpha: 0.06), blurRadius: 2, offset: const Offset(0, 1))] : null,
                    ),
                    child: _label(context, status, label),
                  ),
                ),
              ),
            ),
        ]),
      ),
    );
  }

  /// O nome e a contagem; no carrinho com limite, "2/3", em vermelho quando passa.
  Widget _label(BuildContext context, String status, String label) {
    final c = context.arca;
    return Text.rich(TextSpan(children: [
      TextSpan(
        text: '$label ',
        style: TextStyle(fontWeight: list == status ? FontWeight.w600 : FontWeight.w400, color: list == status ? c.accent : c.text2),
      ),
      if (status == 'CART' && board.cartLimit != null)
        TextSpan(
          text: '${board.cartCount}/${board.cartLimit}',
          style: TextStyle(
            fontFamily: mono,
            fontSize: 12,
            color: board.cartOverLimit ? Theme.of(context).colorScheme.error : c.muted,
            fontWeight: board.cartOverLimit ? FontWeight.w600 : null,
          ),
        )
      else
        TextSpan(text: '${board.tasks(status).length}', style: TextStyle(fontFamily: mono, fontSize: 12, color: c.muted)),
    ]));
  }
}

class _TaskList extends StatelessWidget {
  final ArcaStore store;
  final List<TaskView> tasks;
  final String list;

  const _TaskList({required this.store, required this.tasks, required this.list});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final showProject = store.project == null;
    return RefreshIndicator(
      onRefresh: () => store.peers.isEmpty ? store.reload() : store.sync(),
      child: tasks.isEmpty
          // ListView para o "puxar para atualizar" funcionar mesmo vazio.
          ? ListView(children: [
              Padding(
                padding: const EdgeInsets.all(48),
                child: Text(
                  switch (list) { 'CART' => 'Carrinho vazio.\nPegue algo da estante.', 'SHELF' => 'Estante vazia.', _ => 'Nada concluído hoje.' },
                  textAlign: TextAlign.center,
                  style: TextStyle(color: c.muted),
                ),
              ),
            ])
          : ListView(
              padding: const EdgeInsets.fromLTRB(16, 14, 16, 96),
              children: [
                for (final task in tasks)
                  list == 'DONE' ? DoneRow(store: store, task: task, showProject: showProject) : TaskCard(store: store, task: task, showProject: showProject),
                Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: Text(
                    switch (list) {
                      'SHELF' => 'Deslize para a direita para levar ao carrinho',
                      'CART' => 'Deslize para a direita para concluir, para a esquerda para mandar à estante',
                      _ => 'Deslize para a esquerda para reabrir',
                    },
                    textAlign: TextAlign.center,
                    style: TextStyle(fontSize: 12, color: c.muted),
                  ),
                ),
              ],
            ),
    );
  }
}
