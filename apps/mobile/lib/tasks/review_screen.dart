import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'move_task.dart';

void openReview(BuildContext context, ArcaStore store) {
  Navigator.push(context, MaterialPageRoute(builder: (_) => ReviewScreen(store: store)));
}

/// Uma tarefa parada por vez. A lista é a do começo da revisão; o que já foi decidido fica, mesmo saindo no meio.
class ReviewScreen extends StatefulWidget {
  final ArcaStore store;
  const ReviewScreen({super.key, required this.store});

  @override
  State<ReviewScreen> createState() => _ReviewScreenState();
}

class _ReviewScreenState extends State<ReviewScreen> {
  List<ReviewItem>? _items;
  bool _failed = false;
  bool _busy = false;
  int _index = 0;

  @override
  void initState() {
    super.initState();
    widget.store.startReview().then((items) {
      if (mounted) setState(() => items == null ? _failed = true : _items = items);
    });
  }

  /// Só avança se deu certo.
  Future<void> _decide(Future<bool> Function() action) async {
    setState(() => _busy = true);
    final ok = await action();
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (ok) _index++;
    });
    if (!ok) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(widget.store.error ?? 'Não deu certo. Tente de novo.')));
    }
  }

  Future<void> _delete(TaskView task) async {
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Apagar a tarefa?'),
        content: Text('“${task.title}” some deste e dos outros aparelhos. Não dá para desfazer.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Apagar')),
        ],
      ),
    );
    if (sure == true) await _decide(() => widget.store.deleteTask(task.id));
  }

  Future<void> _toCart(TaskView task) async {
    final messenger = ScaffoldMessenger.of(context);
    var moved = false;
    await _decide(() async => moved = await widget.store.moveTask(task.id, 'CART'));
    if (moved) await warnCartOverflow(messenger, widget.store, task.id);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final items = _items;
    final item = items != null && _index < items.length ? items[_index] : null;
    return Scaffold(
      appBar: AppBar(title: Text(item == null ? 'Rever a estante' : 'Rever a estante · ${_index + 1} de ${items!.length}')),
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: item == null
              ? Center(
                  child: _failed || items != null
                      ? Text(
                          _failed ? 'Não deu para abrir a revisão.' : (items!.isEmpty ? 'Nada para rever na estante.' : 'Revisão concluída.'),
                          style: TextStyle(color: c.muted),
                        )
                      : const CircularProgressIndicator(),
                )
              : Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  Expanded(
                    child: ListView(children: [
                      Text(item.task.title, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w600)),
                      const SizedBox(height: 8),
                      Wrap(spacing: 10, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
                        Text(item.idleLabel, style: TextStyle(fontSize: 13, color: c.muted)),
                        if (item.task.project != null) ProjectPill(item.task.project!),
                        if (item.task.dueLabel != null) Text(item.task.dueLabel!, style: TextStyle(fontSize: 13, color: c.text2)),
                        if (item.task.agent != null) AgentChip(item.task.agent!),
                      ]),
                      if (item.task.notes != null)
                        Padding(padding: const EdgeInsets.only(top: 14), child: Text(item.task.notes!, style: const TextStyle(fontSize: 14, height: 1.4))),
                    ]),
                  ),
                  FilledButton(onPressed: _busy ? null : () => _decide(() => widget.store.keepOnShelf(item.task.id)), child: const Text('Manter na estante')),
                  const SizedBox(height: 8),
                  OutlinedButton(onPressed: _busy ? null : () => _toCart(item.task), child: const Text('Levar ao carrinho')),
                  Row(children: [
                    Expanded(child: TextButton(onPressed: _busy ? null : () => _delete(item.task), child: const Text('Apagar'))),
                    Expanded(child: TextButton(onPressed: _busy ? null : () => setState(() => _index++), child: const Text('Pular'))),
                  ]),
                ]),
        ),
      ),
    );
  }
}
