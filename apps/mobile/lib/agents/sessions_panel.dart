import 'package:flutter/material.dart';

import '../models.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'open_remote.dart';

class SessionsPanel extends StatelessWidget {
  final List<SessionView> sessions;

  const SessionsPanel({super.key, required this.sessions});

  @override
  Widget build(BuildContext context) {
    return Panel(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Column(children: [
        for (final (i, s) in sessions.indexed)
          _SessionRow(session: s, first: i == 0),
      ]),
    );
  }
}

class _SessionRow extends StatelessWidget {
  final SessionView session;
  final bool first;

  const _SessionRow({required this.session, required this.first});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 12),
      decoration: BoxDecoration(border: first ? null : Border(top: BorderSide(color: c.lineSoft))),
      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Padding(padding: const EdgeInsets.only(top: 6), child: StatusDot(session.activity)),
        const SizedBox(width: 12),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text.rich(TextSpan(children: [
              TextSpan(text: session.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
              TextSpan(
                text: ' ${session.activityLabel}',
                style: TextStyle(color: switch (session.activity) { 'working' => c.accent, 'waiting' => c.attention, _ => c.muted }),
              ),
            ]), style: const TextStyle(fontSize: 15)),
            const SizedBox(height: 3),
            Text(
              [
                session.place,
                if (session.taskId != null && session.taskTitle != null) 'em #${session.taskId} ${session.taskTitle}',
                session.activity == 'possibly_stopped' ? 'último sinal ${session.lastSeenLabel}' : session.lastSeenLabel,
              ].join(' · '),
              style: TextStyle(fontSize: 13, color: c.muted),
            ),
            if (session.remoteUrl != null && session.activity != 'ended')
              TextButton.icon(
                style: TextButton.styleFrom(padding: EdgeInsets.zero, visualDensity: VisualDensity.compact),
                onPressed: () => openRemote(context, session.remoteUrl!),
                icon: const Icon(Icons.open_in_new, size: 15),
                label: const Text('Abrir no Claude'),
              ),
          ]),
        ),
      ]),
    );
  }
}
