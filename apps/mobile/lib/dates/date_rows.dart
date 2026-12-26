import 'package:flutter/material.dart';

import '../models.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'due_colors.dart';

class UpcomingRow extends StatelessWidget {
  final UpcomingItemView item;
  final VoidCallback onTap;
  final VoidCallback? onCompleteTask;

  const UpcomingRow({super.key, required this.item, required this.onTap, this.onCompleteTask});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final bdayColor = birthdayColor(context);
    final (badgeText, badgeColor, badgeBg) = switch (item.kind) {
      'event' => ('Evento', c.agent, c.agentTint),
      'task' => ('Tarefa', c.accent, c.accentTint),
      _ => ('Aniv.', bdayColor, bdayColor.withValues(alpha: 0.14)),
    };

    return InkWell(
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(14, 11, 10, 11),
        child: Row(children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 3),
            decoration: BoxDecoration(color: badgeBg, borderRadius: BorderRadius.circular(6)),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (item.kind == 'birthday') ...[
                  Icon(Icons.celebration_outlined, size: 13, color: badgeColor),
                  const SizedBox(width: 4),
                ],
                Text(badgeText, style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: badgeColor)),
              ],
            ),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(item.title, style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w500)),
              if (item.project != null || item.group != null || item.turningAge != null || item.note != null) ...[
                const SizedBox(height: 3),
                Wrap(spacing: 8, runSpacing: 2, crossAxisAlignment: WrapCrossAlignment.center, children: [
                  if (item.project != null)
                    Row(mainAxisSize: MainAxisSize.min, children: [
                      ProjectDot(item.project!, size: 7),
                      const SizedBox(width: 4),
                      Text(item.project!, style: TextStyle(fontSize: 12, color: c.muted)),
                    ]),
                  if (item.group != null) Text(item.group!, style: TextStyle(fontSize: 12, color: c.muted)),
                  if (item.turningAge != null)
                    Text('faz ${item.turningAge} anos', style: TextStyle(fontSize: 12, color: c.muted)),
                  if (item.note != null) Text(item.note!, style: TextStyle(fontSize: 12, color: c.muted)),
                ]),
              ],
            ]),
          ),
          const SizedBox(width: 8),
          Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Text(item.dateLabel, style: TextStyle(fontSize: 12, fontFamily: mono, color: c.muted)),
            Text(
              item.dueLabel,
              style: TextStyle(
                fontSize: 12,
                fontWeight: item.dueState == 'overdue' || item.dueState == 'today' ? FontWeight.w600 : FontWeight.w400,
                color: upcomingDueColor(context, item.dueState),
              ),
            ),
          ]),
          if (onCompleteTask != null) ...[
            const SizedBox(width: 4),
            IconButton(
              tooltip: 'Concluir tarefa',
              onPressed: onCompleteTask,
              icon: Icon(Icons.check_circle_outline, size: 20, color: c.accent),
            ),
          ],
        ]),
      ),
    );
  }
}

class BirthdayRow extends StatelessWidget {
  final BirthdayView item;
  final bool showGroup;
  final VoidCallback onTap;

  const BirthdayRow({super.key, required this.item, required this.showGroup, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final bdayColor = birthdayColor(context);
    return InkWell(
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(14, 11, 14, 11),
        child: Row(children: [
          Container(
            width: 28,
            height: 28,
            decoration: BoxDecoration(
              color: bdayColor.withValues(alpha: 0.14),
              borderRadius: BorderRadius.circular(8),
            ),
            child: Icon(Icons.celebration_outlined, size: 16, color: bdayColor),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [
                Flexible(
                  child: Text(item.name, style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w500)),
                ),
                if (showGroup) ...[
                  const SizedBox(width: 8),
                  Text(item.group, style: TextStyle(fontSize: 12, color: c.muted)),
                ],
              ]),
              if (item.turningAge != null || item.note != null) ...[
                const SizedBox(height: 2),
                Text(
                  [
                    if (item.turningAge != null) 'faz ${item.turningAge} anos',
                    if (item.note != null) item.note!,
                  ].join(' · '),
                  style: TextStyle(fontSize: 12, color: c.muted),
                ),
              ],
            ]),
          ),
          const SizedBox(width: 8),
          Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Text(item.dateLabel, style: TextStyle(fontSize: 12, fontFamily: mono, color: c.muted)),
            Text(
              item.dueLabel,
              style: TextStyle(
                fontSize: 12,
                fontWeight: item.dueState == 'today' ? FontWeight.w600 : FontWeight.w400,
                color: upcomingDueColor(context, item.dueState),
              ),
            ),
          ]),
        ]),
      ),
    );
  }
}
