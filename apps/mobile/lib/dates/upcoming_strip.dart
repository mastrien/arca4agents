import 'package:flutter/material.dart';

import '../models.dart';
import '../theme.dart';
import 'due_colors.dart';

class UpcomingStrip extends StatelessWidget {
  final List<UpcomingItemView> items;
  final VoidCallback onTap;

  const UpcomingStrip({super.key, required this.items, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final hasUrgent = items.any((i) => i.dueState == 'overdue' || i.dueState == 'today');

    return Material(
      color: c.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: BorderSide(color: hasUrgent ? c.attentionDot.withValues(alpha: 0.45) : c.line),
      ),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(12, 10, 8, 10),
          child: Row(children: [
            Icon(Icons.event_outlined, size: 17, color: hasUrgent ? c.attention : c.accent),
            const SizedBox(width: 8),
            Expanded(
              child: LayoutBuilder(builder: (context, constraints) {
                final textDirection = Directionality.of(context);
                final textScaler = MediaQuery.textScalerOf(context);
                final baseStyle = DefaultTextStyle.of(context).style.merge(const TextStyle(fontSize: 12));
                final candidates = items.take(4).toList();
                const gap = 6.0;

                double measureChip(UpcomingItemView item) {
                  final tp = TextPainter(
                    text: TextSpan(
                      style: baseStyle,
                      children: [
                        TextSpan(text: item.title, style: const TextStyle(fontWeight: FontWeight.w500)),
                        TextSpan(
                          text: ' · ${item.dueLabel}',
                          style: TextStyle(
                            fontWeight: item.kind == 'birthday' && item.dueState == 'today' ? FontWeight.w700 : null,
                          ),
                        ),
                      ],
                    ),
                    textDirection: textDirection,
                    textScaler: textScaler,
                    maxLines: 1,
                  )..layout();
                  final iconAndBorder = item.kind == 'birthday' ? 20.0 : 0.0;
                  return (tp.width + 20.0 + iconAndBorder).clamp(0.0, _UpcomingStripChip.maxWidth);
                }

                double measureMore(int count) {
                  final tp = TextPainter(
                    text: TextSpan(
                      text: '+$count',
                      style: baseStyle.copyWith(color: c.muted, fontWeight: FontWeight.w600),
                    ),
                    textDirection: textDirection,
                    textScaler: textScaler,
                    maxLines: 1,
                  )..layout();
                  return tp.width;
                }

                final widths = [for (final item in candidates) measureChip(item)];
                var fitCount = 0;
                for (var k = candidates.length; k >= 0; k--) {
                  var total = 0.0;
                  for (var i = 0; i < k; i++) {
                    total += widths[i];
                  }
                  if (k > 1) total += (k - 1) * gap;
                  final remaining = items.length - k;
                  if (remaining > 0) {
                    total += (k > 0 ? gap : 0) + measureMore(remaining);
                  }
                  if (total <= constraints.maxWidth) {
                    fitCount = k;
                    break;
                  }
                }

                final visible = candidates.take(fitCount).toList();
                final restCount = items.length - visible.length;

                return Row(children: [
                  for (var i = 0; i < visible.length; i++) ...[
                    if (i > 0) const SizedBox(width: gap),
                    _UpcomingStripChip(item: visible[i]),
                  ],
                  if (restCount > 0) ...[
                    if (visible.isNotEmpty) const SizedBox(width: gap),
                    Flexible(
                      child: Text(
                        '+$restCount',
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(fontSize: 12, color: c.muted, fontWeight: FontWeight.w600),
                      ),
                    ),
                  ],
                ]);
              }),
            ),
            Icon(Icons.chevron_right, size: 18, color: c.muted),
          ]),
        ),
      ),
    );
  }
}

class _UpcomingStripChip extends StatelessWidget {
  static const double maxWidth = 200.0;
  final UpcomingItemView item;

  const _UpcomingStripChip({required this.item});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final isBirthday = item.kind == 'birthday';
    final bdayColor = birthdayColor(context);
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: maxWidth),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
        decoration: BoxDecoration(
          color: isBirthday
              ? bdayColor.withValues(alpha: item.dueState == 'today' ? 0.22 : 0.14)
              : item.dueState == 'overdue'
                  ? Theme.of(context).colorScheme.error.withValues(alpha: 0.1)
                  : item.dueState == 'today'
                      ? c.attentionTint
                      : c.recessed,
          borderRadius: BorderRadius.circular(999),
          border: isBirthday ? Border.all(color: bdayColor.withValues(alpha: 0.35)) : null,
        ),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          if (isBirthday) ...[
            Icon(Icons.celebration_outlined, size: 14, color: bdayColor),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: Text.rich(
              TextSpan(children: [
                TextSpan(
                  text: item.title,
                  style: TextStyle(fontWeight: FontWeight.w500, color: isBirthday ? bdayColor : c.text),
                ),
                TextSpan(
                  text: ' · ${item.dueLabel}',
                  style: TextStyle(
                    fontWeight: isBirthday && item.dueState == 'today' ? FontWeight.w700 : null,
                    color: isBirthday ? bdayColor : upcomingDueColor(context, item.dueState),
                  ),
                ),
              ]),
              style: const TextStyle(fontSize: 12),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ]),
      ),
    );
  }
}
