import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../models.dart';
import '../theme.dart';
import '../ui/common.dart';

/// Modo de seleção múltipla: marca tarefas do carrinho e da estante e copia uma mensagem com
/// elas para a área de transferência (ver `tasksMessage`), para passar contexto a um agente.
class TaskPickerScreen extends StatefulWidget {
  final Board board;
  const TaskPickerScreen({super.key, required this.board});

  @override
  State<TaskPickerScreen> createState() => _TaskPickerScreenState();
}

class _TaskPickerScreenState extends State<TaskPickerScreen> {
  final selected = <int>{};

  List<TaskView> get all => [...widget.board.cart, ...widget.board.shelf];

  Future<void> copy() async {
    // Na ordem do quadro (carrinho, depois estante), não na dos toques.
    final tasks = all.where((t) => selected.contains(t.id)).toList();
    if (tasks.isEmpty) return;
    await Clipboard.setData(ClipboardData(text: tasksMessage(tasks)));
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(tasks.length == 1 ? '1 tarefa copiada' : '${tasks.length} tarefas copiadas')));
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final allSelected = all.isNotEmpty && all.every((t) => selected.contains(t.id));
    Widget section(String title, List<TaskView> tasks) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          SectionTitle('$title · ${tasks.length}'),
          Panel(
            padding: const EdgeInsets.symmetric(vertical: 4),
            // Material próprio: o fundo do Panel esconderia o toque das linhas.
            child: Material(
              type: MaterialType.transparency,
              child: Column(children: [
                for (final t in tasks)
                  CheckboxListTile(
                    value: selected.contains(t.id),
                    onChanged: (v) => setState(() => v == true ? selected.add(t.id) : selected.remove(t.id)),
                    controlAffinity: ListTileControlAffinity.leading,
                    dense: true,
                    title: Text(t.title, style: const TextStyle(fontSize: 15)),
                    subtitle: Text(['#${t.id}', ?t.project, ?t.dueLabel].join(' · '), style: TextStyle(fontSize: 12, color: c.muted)),
                  ),
              ]),
            ),
          ),
          const SizedBox(height: 16),
        ]);

    return Scaffold(
      body: SafeArea(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          ScreenHeader(
            'Selecionar tarefas',
            back: true,
            trailing: TextButton(
              onPressed: all.isEmpty ? null : () => setState(() => allSelected ? selected.clear() : selected.addAll(all.map((t) => t.id))),
              child: Text(allSelected ? 'Nenhuma' : 'Todas'),
            ),
          ),
          Expanded(
            child: ListView(padding: const EdgeInsets.fromLTRB(16, 0, 16, 16), children: [
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: Text('Marque as tarefas e copie numa mensagem para colar no agente.', style: TextStyle(fontSize: 13, color: c.text2)),
              ),
              if (widget.board.cart.isNotEmpty) section('Carrinho', widget.board.cart),
              if (widget.board.shelf.isNotEmpty) section('Estante', widget.board.shelf),
            ]),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
            child: FilledButton.icon(
              onPressed: selected.isEmpty ? null : copy,
              icon: const Icon(Icons.copy, size: 18),
              label: Text(selected.isEmpty ? 'Marque as tarefas' : 'Copiar ${selected.length} para a área de transferência'),
            ),
          ),
        ]),
      ),
    );
  }
}
