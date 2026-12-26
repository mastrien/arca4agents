import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/chips.dart';

Future<void> showTrackedDateSheet(BuildContext context, ArcaStore store, {UpcomingItemView? existing}) {
  final titleCtrl = TextEditingController(text: existing?.title ?? '');
  final dateCtrl = TextEditingController(text: existing?.date ?? '');
  final noteCtrl = TextEditingController(text: existing?.note ?? '');
  String selectedProject = existing?.project ?? '';
  final projects = store.board?.projects ?? [];

  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    builder: (ctx) {
      String? localError;
      bool busy = false;
      return StatefulBuilder(builder: (ctx, setSheetState) {
        final c = ctx.arca;
        return Padding(
          padding: EdgeInsets.fromLTRB(20, 18, 20, MediaQuery.viewInsetsOf(ctx).bottom + 20),
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  existing == null ? 'Nova data / evento' : 'Editar data',
                  style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700),
                ),
                const SizedBox(height: 12),
                if (localError != null) ...[
                  Text(localError!, style: TextStyle(color: Theme.of(ctx).colorScheme.error, fontSize: 13)),
                  const SizedBox(height: 8),
                ],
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
                      onTap: () => setSheetState(() => dateCtrl.text = preset),
                    ),
                ]),
                if (projects.isNotEmpty) ...[
                  const SizedBox(height: 12),
                  Text('Projeto', style: TextStyle(fontSize: 12, color: c.muted)),
                  const SizedBox(height: 6),
                  Wrap(spacing: 6, runSpacing: 6, children: [
                    SmallChip(
                      label: 'Sem projeto',
                      selected: selectedProject.isEmpty,
                      onTap: () => setSheetState(() => selectedProject = ''),
                    ),
                    for (final p in selectableProjects(projects, selectedProject))
                      SmallChip(
                        label: p.name,
                        selected: selectedProject == p.name,
                        onTap: () => setSheetState(() => selectedProject = p.name),
                      ),
                  ]),
                ],
                const SizedBox(height: 10),
                TextField(
                  controller: noteCtrl,
                  decoration: const InputDecoration(labelText: 'Nota (opcional)'),
                ),
                const SizedBox(height: 16),
                Row(children: [
                  if (existing != null)
                    TextButton(
                      onPressed: busy
                          ? null
                          : () async {
                              setSheetState(() {
                                busy = true;
                                localError = null;
                              });
                              final ok = await store.deleteTrackedDate(existing.id);
                              if (!ctx.mounted) return;
                              if (ok) {
                                Navigator.pop(ctx);
                              } else {
                                setSheetState(() {
                                  busy = false;
                                  localError = store.error;
                                });
                              }
                            },
                      child: Text('Dispensar', style: TextStyle(color: Theme.of(ctx).colorScheme.error)),
                    ),
                  const Spacer(),
                  TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('Cancelar')),
                  const SizedBox(width: 8),
                  FilledButton(
                    style: FilledButton.styleFrom(backgroundColor: c.accent),
                    onPressed: busy
                        ? null
                        : () async {
                            setSheetState(() {
                              busy = true;
                              localError = null;
                            });
                            final ok = existing == null
                                ? await store.addTrackedDate(
                                    title: titleCtrl.text.trim(),
                                    date: dateCtrl.text.trim(),
                                    project: selectedProject.isEmpty ? null : selectedProject,
                                    note: noteCtrl.text.trim().isEmpty ? null : noteCtrl.text.trim(),
                                  )
                                : await store.editTrackedDate(
                                    existing.id,
                                    title: titleCtrl.text.trim(),
                                    date: dateCtrl.text.trim(),
                                    project: selectedProject,
                                    note: noteCtrl.text.trim(),
                                  );
                            if (!ctx.mounted) return;
                            if (ok) {
                              Navigator.pop(ctx);
                            } else {
                              setSheetState(() {
                                busy = false;
                                localError = store.error;
                              });
                            }
                          },
                    child: const Text('Salvar'),
                  ),
                ]),
              ],
            ),
          ),
        );
      });
    },
  );
}
