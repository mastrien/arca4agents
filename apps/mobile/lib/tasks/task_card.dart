import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import 'move_task.dart';
import 'task_meta.dart';
import 'task_sheet.dart';

/// Deslizar para a direita avança (estante → carrinho → feita); para a esquerda, volta.
class TaskCard extends StatelessWidget {
  final ArcaStore store;
  final TaskView task;
  final bool showProject;

  const TaskCard({super.key, required this.store, required this.task, required this.showProject});

  String? get _forward => switch (task.status) { 'SHELF' => 'CART', 'CART' => 'DONE', _ => null };
  String? get _back => switch (task.status) { 'DONE' => 'CART', 'CART' => 'SHELF', _ => null };

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final working = task.workingAgents.isNotEmpty;
    final shelf = task.status == 'SHELF';

    Widget swipe(String? target, bool forward) => Container(
          alignment: forward ? Alignment.centerLeft : Alignment.centerRight,
          padding: const EdgeInsets.symmetric(horizontal: 18),
          decoration: BoxDecoration(color: forward ? c.accent : c.muted, borderRadius: BorderRadius.circular(14)),
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            Icon(
              switch (target) { 'DONE' => Icons.check, 'CART' => forward ? Icons.arrow_forward : Icons.undo, _ => Icons.arrow_back },
              color: Colors.white,
              size: 18,
            ),
            const SizedBox(width: 8),
            Text(
              switch (target) { 'DONE' => 'Concluir', 'CART' => forward ? 'Carrinho' : 'Reabrir', 'SHELF' => 'Estante', _ => '' },
              style: const TextStyle(color: Colors.white, fontWeight: FontWeight.w600),
            ),
          ]),
        );

    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Dismissible(
        key: ValueKey('${task.id}-${task.status}'),
        direction: _forward == null
            ? DismissDirection.endToStart
            : _back == null
                ? DismissDirection.startToEnd
                : DismissDirection.horizontal,
        background: swipe(_forward, true),
        secondaryBackground: swipe(_back, false),
        confirmDismiss: (direction) async {
          final target = direction == DismissDirection.startToEnd ? _forward : _back;
          if (target != null) await moveWithUndo(context, store, task, target);
          return false; // o board recarregado já tira o cartão da lista
        },
        child: Material(
          color: shelf ? c.surface.withValues(alpha: 0.7) : c.surface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(14),
            side: BorderSide(color: working ? c.accentLine : c.line),
          ),
          child: InkWell(
            borderRadius: BorderRadius.circular(14),
            onTap: () => showTaskSheet(context, store, task: task),
            child: Container(
              // Sem a largura cheia o Dismissible deixa o cartão com a largura do conteúdo.
              width: double.infinity,
              padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(task.title, style: TextStyle(fontSize: 16, fontWeight: shelf ? FontWeight.w400 : FontWeight.w500, color: shelf ? c.text2 : c.text)),
                if (task.expiredLabel != null) ExpiredMark(store: store, task: task),
                TaskMeta(task: task, showProject: showProject),
                if (working)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Row(children: [
                      Container(width: 7, height: 7, decoration: BoxDecoration(shape: BoxShape.circle, color: c.ok)),
                      const SizedBox(width: 8),
                      Expanded(child: Text('${task.workingAgents.join(', ')} trabalhando nisto', style: TextStyle(fontSize: 12, color: c.accent))),
                    ]),
                  ),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}

class DoneRow extends StatelessWidget {
  final ArcaStore store;
  final TaskView task;
  final bool showProject;
  const DoneRow({super.key, required this.store, required this.task, required this.showProject});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final details = [
      if (showProject && task.project != null) task.project!,
      if (task.daily)
        'diária · volta amanhã'
      else if (task.repeatLabel != null)
        '${task.repeatLabel!}${task.nextRepeatDate != null ? ' · próxima em ${task.nextRepeatDate}' : ''}',
      if (task.agent != null) 'por ${task.agent}',
      ?task.doneTime,
    ];
    return Dismissible(
      key: ValueKey('${task.id}-${task.status}'),
      direction: DismissDirection.endToStart,
      background: Container(
        alignment: Alignment.centerRight,
        padding: const EdgeInsets.symmetric(horizontal: 18),
        color: c.muted,
        child: const Text('Reabrir', style: TextStyle(color: Colors.white, fontWeight: FontWeight.w600)),
      ),
      confirmDismiss: (_) async {
        await moveWithUndo(context, store, task, 'CART');
        return false;
      },
      child: InkWell(
        onTap: () => showTaskSheet(context, store, task: task),
        child: Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 4),
          decoration: BoxDecoration(border: Border(bottom: BorderSide(color: c.line))),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Padding(padding: const EdgeInsets.only(top: 2), child: Icon(Icons.check, size: 18, color: c.ok)),
            const SizedBox(width: 12),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(task.title, style: TextStyle(fontSize: 15, color: c.text2)),
                if (details.isNotEmpty || task.daily)
                  Padding(
                    padding: const EdgeInsets.only(top: 3),
                    child: Wrap(
                      spacing: 6,
                      runSpacing: 4,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        if (details.isNotEmpty) Text(details.join(' · '), style: TextStyle(fontSize: 12, color: c.muted)),
                        if (task.daily) StreakBadge(streak: task.streak),
                      ],
                    ),
                  ),
              ]),
            ),
          ]),
        ),
      ),
    );
  }
}
