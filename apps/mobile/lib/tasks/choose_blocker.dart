import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';

/// Formulário de tarefa: cria (sem `task`) ou edita.
/// Escolhe uma tarefa para bloquear `id`. As que acabaram de sair da lista (`before`) podem voltar.
Future<Blocker?> chooseBlocker(BuildContext context, ArcaStore store, int id, List<Blocker> before, List<Blocker> chosen) async {
  final List<Blocker> options;
  try {
    options = [...before, ...await store.blockerOptions(id)].where((o) => !chosen.any((b) => b.id == o.id)).toList();
  } catch (e) {
    store.reportError('$e');
    return null;
  }
  if (!context.mounted) return null;
  var query = '';
  return showModalBottomSheet<Blocker>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (context) => StatefulBuilder(builder: (context, setState) {
      final shown = options.where((o) => '#${o.id} ${o.title}'.toLowerCase().contains(query)).toList();
      return Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.of(context).viewInsets.bottom),
        child: SizedBox(
          height: MediaQuery.of(context).size.height * 0.6,
          child: Column(children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 20),
              child: TextField(
                decoration: const InputDecoration(hintText: 'Buscar tarefa', prefixIcon: Icon(Icons.search)),
                onChanged: (v) => setState(() => query = v.trim().toLowerCase()),
              ),
            ),
            Expanded(
              child: shown.isEmpty
                  ? const Center(child: Text('Nenhuma tarefa pode bloquear esta.'))
                  : ListView.builder(
                      itemCount: shown.length,
                      itemBuilder: (_, i) => ListTile(
                        title: Text(shown[i].title),
                        subtitle: Text(['#${shown[i].id}', ?shown[i].project].join(' · ')),
                        onTap: () => Navigator.pop(context, shown[i]),
                      ),
                    ),
            ),
          ]),
        ),
      );
    }),
  );
}
