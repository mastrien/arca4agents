import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';

/// Move a tarefa e mostra um aviso com o que mudou e um "Desfazer", que a devolve para onde estava
/// (para o caso de um deslize sem querer).
Future<void> moveWithUndo(BuildContext context, ArcaStore store, TaskView task, String target) async {
  final messenger = ScaffoldMessenger.of(context);
  final from = task.status;
  if (!await store.moveTask(task.id, target)) return;
  final what = switch ((from, target)) {
    ('DONE', 'CART') => 'reaberta',
    (_, 'DONE') => 'concluída',
    (_, 'CART') => 'foi para o carrinho',
    (_, 'SHELF') => 'foi para a estante',
    _ => 'movida',
  };
  final overflow = target == 'CART' ? await store.cartOverflow(task.id) : null;
  final text = Text('“${task.title}” $what', maxLines: 2, overflow: TextOverflow.ellipsis);
  messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(
      content: overflow == null ? text : _CartOverflowNotice(store: store, messenger: messenger, overflow: overflow, header: text),
      duration: Duration(seconds: overflow == null ? 4 : 10),
      // Com ação, o Flutter mantém o aviso até ele ser fechado; aqui ele some sozinho.
      persist: false,
      action: SnackBarAction(label: 'Desfazer', onPressed: () => store.restoreTask(task)),
    ));
}

/// Conteúdo do aviso de carrinho acima do limite, com a ação de devolver a tarefa sugerida.
class _CartOverflowNotice extends StatelessWidget {
  final ArcaStore store;
  final ScaffoldMessengerState messenger;
  final CartOverflow overflow;
  final Widget? header;
  const _CartOverflowNotice({required this.store, required this.messenger, required this.overflow, this.header});

  @override
  Widget build(BuildContext context) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        ?header,
        Text(overflow.message),
        TextButton(
          style: TextButton.styleFrom(
            padding: EdgeInsets.zero,
            alignment: Alignment.centerLeft,
            foregroundColor: Theme.of(context).colorScheme.inversePrimary,
          ),
          onPressed: () {
            messenger.hideCurrentSnackBar();
            store.moveTask(overflow.taskId, 'SHELF');
          },
          child: Text('Devolver “${overflow.taskTitle}” à estante', maxLines: 2, overflow: TextOverflow.ellipsis),
        ),
      ]);
}

/// Avisa se a tarefa [id], que acabou de entrar no carrinho, passou do limite.
Future<void> warnCartOverflow(ScaffoldMessengerState? messenger, ArcaStore store, int id) async {
  final overflow = await store.cartOverflow(id);
  if (overflow == null || messenger == null) return;
  messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(
      content: _CartOverflowNotice(store: store, messenger: messenger, overflow: overflow),
      duration: const Duration(seconds: 10),
    ));
}
