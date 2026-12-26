import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';

/// Tamanho máximo do motivo da rejeição (`MAX_REJECTION_REASON` no núcleo).
const maxRejectionReason = 500;

/// Pede um motivo opcional (o agente lê em `list_suggestions`) e rejeita a sugestão.
Future<void> rejectSuggestion(BuildContext context, ArcaStore store, SuggestionView s) async {
  final reason = TextEditingController();
  final ok = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      title: const Text('Rejeitar sugestão'),
      content: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text('${s.agent} propõe ${s.summary} #${s.taskId} ${s.taskTitle}', style: const TextStyle(fontSize: 14, height: 1.4)),
        const SizedBox(height: 12),
        TextField(
          controller: reason,
          autofocus: true,
          minLines: 1,
          maxLines: 4,
          maxLength: maxRejectionReason,
          textCapitalization: TextCapitalization.sentences,
          decoration: const InputDecoration(labelText: 'Motivo (opcional)', helperText: 'O agente vê este motivo.'),
        ),
      ]),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancelar')),
        FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Rejeitar')),
      ],
    ),
  );
  // Sem dispose: o diálogo ainda usa o controlador na animação de saída (como em `_paste`).
  if (ok == true) await store.reject(s.id, reason: reason.text);
}
