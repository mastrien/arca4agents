// O que espera o usuário na tela de agentes: decisões, sessões e sugestões.
import 'package:flutter/material.dart';

import '../decisions/decision_detail_screen.dart';
import '../decisions/decisions_screen.dart';
import '../models.dart';
import '../store.dart';
import '../tasks/move_task.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'open_remote.dart';
import 'reject_suggestion.dart';

/// Atalho para a tela de decisões, com a contagem das pendentes.
class DecisionsLink extends StatelessWidget {
  final ArcaStore store;
  final int pending;

  const DecisionsLink({super.key, required this.store, required this.pending});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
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
                color: pending > 0 ? c.attention : c.muted,
                size: 20,
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Text(
                  'Decisões',
                  style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.text),
                ),
              ),
              if (pending > 0)
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                  decoration: BoxDecoration(
                    color: c.attentionTint,
                    borderRadius: BorderRadius.circular(999),
                  ),
                  child: Text(
                    '$pending pendente${pending == 1 ? '' : 's'}',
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
    );
  }
}

class DecisionCard extends StatelessWidget {
  final ArcaStore store;
  final DecisionSummaryView decision;

  const DecisionCard({super.key, required this.store, required this.decision});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: InkWell(
        borderRadius: BorderRadius.circular(14),
        onTap: () => Navigator.push(
          context,
          MaterialPageRoute(builder: (_) => DecisionDetailScreen(store: store, decisionId: decision.id)),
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
                    Text(decision.title, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.attention)),
                    const SizedBox(height: 2),
                    Text(
                      '${decision.kind == 'APPROVAL' ? 'Aprovação' : decision.allowMultiple ? 'Múltipla escolha' : 'Alternativas'}'
                      '${decision.project != null ? ' · @${decision.project}' : ''}'
                      ' · ${decision.createdLabel}',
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
    );
  }
}

class WaitingCard extends StatelessWidget {
  final SessionView session;

  const WaitingCard({super.key, required this.session});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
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
                TextSpan(text: session.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
                const TextSpan(text: ' está esperando você'),
              ]), style: TextStyle(fontSize: 15, color: c.attention)),
              const SizedBox(height: 2),
              Text('${session.place} · ${session.lastSeenLabel}${session.remoteUrl == null ? ' · responda no PC' : ''}', style: TextStyle(fontSize: 13, color: c.attention)),
              if (session.remoteUrl != null) ...[
                const SizedBox(height: 8),
                FilledButton.tonalIcon(
                  onPressed: () => openRemote(context, session.remoteUrl!),
                  icon: const Icon(Icons.open_in_new, size: 16),
                  label: const Text('Abrir no Claude'),
                ),
              ],
            ]),
          ),
        ]),
      ),
    );
  }
}

class SuggestionCard extends StatelessWidget {
  final ArcaStore store;
  final SuggestionView suggestion;

  const SuggestionCard({super.key, required this.store, required this.suggestion});

  Future<void> _approve(BuildContext context) async {
    // Antes de aprovar: o cartão sai da tela quando a sugestão se resolve.
    final messenger = ScaffoldMessenger.maybeOf(context);
    final approved = await store.approve(suggestion.id);
    if (approved && suggestion.entersCart) await warnCartOverflow(messenger, store, suggestion.taskId);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Panel(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text.rich(TextSpan(children: [
            TextSpan(text: suggestion.agent, style: const TextStyle(fontWeight: FontWeight.w600)),
            const TextSpan(text: ' propõe '),
            TextSpan(text: suggestion.summary, style: const TextStyle(fontWeight: FontWeight.w600)),
            TextSpan(text: ' #${suggestion.taskId} ${suggestion.taskTitle}'),
          ]), style: const TextStyle(fontSize: 15, height: 1.4)),
          if (suggestion.reason != null)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text('“${suggestion.reason}”', style: TextStyle(fontSize: 14, fontStyle: FontStyle.italic, color: c.text2, height: 1.4)),
            ),
          if (suggestion.notes != null) ...[
            const SizedBox(height: 8),
            Text('Notas propostas', style: TextStyle(fontSize: 12, color: c.muted)),
            Text(suggestion.notes!, style: const TextStyle(fontSize: 14, height: 1.4)),
          ],
          Padding(padding: const EdgeInsets.only(top: 4), child: Text(suggestion.createdLabel, style: TextStyle(fontSize: 12, color: c.muted))),
          const SizedBox(height: 10),
          Row(children: [
            Expanded(child: OutlinedButton(onPressed: () => rejectSuggestion(context, store, suggestion), child: const Text('Rejeitar'))),
            const SizedBox(width: 8),
            Expanded(child: FilledButton(onPressed: () => _approve(context), child: const Text('Aprovar'))),
          ]),
        ]),
      ),
    );
  }
}
