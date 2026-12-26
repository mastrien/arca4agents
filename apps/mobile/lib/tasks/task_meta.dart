import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'move_task.dart';

class StreakBadge extends StatelessWidget {
  final int streak;
  const StreakBadge({super.key, required this.streak});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final active = streak > 0;
    final label = active
        ? 'Sequência de $streak ${streak == 1 ? 'dia' : 'dias'}'
        : 'Sem sequência ativa';
    return Semantics(
      label: label,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
        decoration: BoxDecoration(
          color: active ? c.attentionTint : c.recessed,
          borderRadius: BorderRadius.circular(99),
        ),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Icon(
            Icons.local_fire_department_rounded,
            size: 13,
            color: active ? c.attentionDot : c.muted,
          ),
          const SizedBox(width: 2),
          Text(
            '$streak',
            style: TextStyle(
              fontFamily: mono,
              fontSize: 11,
              fontWeight: FontWeight.w600,
              color: active ? c.attention : c.muted,
            ),
          ),
        ]),
      ),
    );
  }
}

class TaskMeta extends StatelessWidget {
  final TaskView task;
  final bool showProject;
  const TaskMeta({super.key, required this.task, required this.showProject});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final style = TextStyle(fontSize: 13, color: c.muted);
    final items = <Widget>[
      if (showProject && task.project != null)
        Row(mainAxisSize: MainAxisSize.min, children: [ProjectDot(task.project!), const SizedBox(width: 5), Text(task.project!, style: style)]),
      if (task.daily) ...[
        Row(mainAxisSize: MainAxisSize.min, children: [Icon(Icons.replay, size: 13, color: c.muted), const SizedBox(width: 4), Text('diária', style: style)]),
        StreakBadge(streak: task.streak),
      ],
      if (!task.daily && task.repeatLabel != null)
        Row(mainAxisSize: MainAxisSize.min, children: [Icon(Icons.event_repeat, size: 13, color: c.muted), const SizedBox(width: 4), Text(task.repeatLabel!, style: style)]),
      if (task.blockedLabel != null)
        Row(mainAxisSize: MainAxisSize.min, children: [
          Icon(Icons.lock_outline, size: 13, color: c.muted),
          const SizedBox(width: 4),
          Flexible(child: Text(task.blockedLabel!, style: style)),
        ]),
      if (task.dueLabel != null)
        Text(
          task.dueLabel!,
          style: switch (task.dueState) {
            'overdue' => style.copyWith(color: c.attention, fontWeight: FontWeight.w600),
            'today' => style.copyWith(color: c.accent, fontWeight: FontWeight.w600),
            _ => style,
          },
        ),
      if (task.ageLabel != null)
        Semantics(
          label: 'Criada ${task.ageLabel}',
          excludeSemantics: true,
          child: Row(mainAxisSize: MainAxisSize.min, children: [Icon(Icons.schedule, size: 13, color: c.muted), const SizedBox(width: 4), Text(task.ageLabel!, style: style)]),
        ),
      if (task.notes != null) Icon(Icons.notes, size: 14, color: c.muted, semanticLabel: 'Tem notas'),
      if (task.agent != null) AgentChip(task.agent!),
    ];
    if (items.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Wrap(spacing: 10, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: items),
    );
  }
}

/// Marca de que a tarefa passou do tempo de vida no carrinho. Tocar mostra o que fazer com ela.
class ExpiredMark extends StatelessWidget {
  final ArcaStore store;
  final TaskView task;
  const ExpiredMark({super.key, required this.store, required this.task});

  void _choose(BuildContext context) => showModalBottomSheet<void>(
        context: context,
        showDragHandle: true,
        builder: (sheet) {
          ListTile option(IconData icon, String label, VoidCallback action, {String? detail}) => ListTile(
                leading: Icon(icon),
                title: Text(label),
                subtitle: detail == null ? null : Text(detail),
                onTap: () {
                  Navigator.pop(sheet);
                  action();
                },
              );
          return SafeArea(
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
                child: Text('“${task.title}” está ${task.expiredLabel}', style: const TextStyle(fontWeight: FontWeight.w600)),
              ),
              option(Icons.check, 'Concluir', () => moveWithUndo(context, store, task, 'DONE')),
              option(Icons.arrow_back, 'Devolver à estante', () => moveWithUndo(context, store, task, 'SHELF')),
              option(Icons.more_time, 'Mais dias', () => store.keepTask(task.id), detail: 'Recomeça a contagem'),
            ]),
          );
        },
      );

  @override
  Widget build(BuildContext context) {
    final error = Theme.of(context).colorScheme.error;
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: () => _choose(context),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            Icon(Icons.schedule, size: 14, color: error),
            const SizedBox(width: 4),
            Flexible(child: Text(task.expiredLabel!, style: TextStyle(fontSize: 13, color: error, fontWeight: FontWeight.w600))),
          ]),
        ),
      ),
    );
  }
}
