import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/chips.dart';
import 'date_form_sheet.dart';

Future<void> showTrackedDateSheet(BuildContext context, ArcaStore store, {UpcomingItemView? existing}) {
  final titleCtrl = TextEditingController(text: existing?.title ?? '');
  final dateCtrl = TextEditingController(text: existing?.date ?? '');
  final noteCtrl = TextEditingController(text: existing?.note ?? '');
  String selectedProject = existing?.project ?? '';
  final projects = store.board?.projects ?? [];

  Future<bool> save() {
    final title = titleCtrl.text.trim(), date = dateCtrl.text.trim(), note = noteCtrl.text.trim();
    if (existing == null) {
      return store.addTrackedDate(
        title: title,
        date: date,
        project: selectedProject.isEmpty ? null : selectedProject,
        note: note.isEmpty ? null : note,
      );
    }
    // Na edição, vazio apaga o valor que havia.
    return store.editTrackedDate(existing.id, title: title, date: date, project: selectedProject, note: note);
  }

  return showDateFormSheet(
    context,
    store: store,
    title: existing == null ? 'Nova data / evento' : 'Editar data',
    onSave: save,
    deleteLabel: 'Dispensar',
    onDelete: existing == null ? null : () => store.deleteTrackedDate(existing.id),
    fields: (context, setState) => [
      TextField(
        controller: titleCtrl,
        autofocus: existing == null,
        decoration: const InputDecoration(labelText: 'Título'),
      ),
      const SizedBox(height: 10),
      TextField(
        controller: dateCtrl,
        decoration: const InputDecoration(
          labelText: 'Data',
          hintText: 'hoje, amanhã, +7d, DD/MM/AAAA ou AAAA-MM-DD',
        ),
      ),
      const SizedBox(height: 8),
      Wrap(spacing: 6, children: [
        for (final preset in ['hoje', 'amanhã', '+7d', '+30d'])
          SmallChip(
            label: preset,
            selected: dateCtrl.text.trim() == preset,
            onTap: () => setState(() => dateCtrl.text = preset),
          ),
      ]),
      if (projects.isNotEmpty) ...[
        const SizedBox(height: 12),
        Text('Projeto', style: TextStyle(fontSize: 12, color: context.arca.muted)),
        const SizedBox(height: 6),
        Wrap(spacing: 6, runSpacing: 6, children: [
          SmallChip(
            label: 'Sem projeto',
            selected: selectedProject.isEmpty,
            onTap: () => setState(() => selectedProject = ''),
          ),
          for (final p in selectableProjects(projects, selectedProject))
            SmallChip(
              label: p.name,
              selected: selectedProject == p.name,
              onTap: () => setState(() => selectedProject = p.name),
            ),
        ]),
      ],
      const SizedBox(height: 10),
      TextField(
        controller: noteCtrl,
        decoration: const InputDecoration(labelText: 'Nota (opcional)'),
      ),
    ],
  );
}
