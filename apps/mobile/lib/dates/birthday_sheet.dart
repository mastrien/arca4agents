import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/chips.dart';

({int month, int day, int? year})? _parseBirthdayDate(String raw) {
  final s = raw.trim();
  final dmy = RegExp(r'^(\d{1,2})/(\d{1,2})(?:/(\d{4}))?$').firstMatch(s);
  if (dmy != null) {
    return (
      day: int.parse(dmy.group(1)!),
      month: int.parse(dmy.group(2)!),
      year: dmy.group(3) != null ? int.parse(dmy.group(3)!) : null,
    );
  }
  final ymd = RegExp(r'^(\d{4})-(\d{1,2})-(\d{1,2})$').firstMatch(s);
  if (ymd != null) {
    return (
      year: int.parse(ymd.group(1)!),
      month: int.parse(ymd.group(2)!),
      day: int.parse(ymd.group(3)!),
    );
  }
  return null;
}

Future<void> showBirthdaySheet(BuildContext context, ArcaStore store, {BirthdayView? existing}) {
  final nameCtrl = TextEditingController(text: existing?.name ?? '');
  final dateCtrl = TextEditingController(text: existing?.dateLabel ?? '');
  final groupCtrl = TextEditingController(text: existing?.group ?? '');
  final noteCtrl = TextEditingController(text: existing?.note ?? '');
  final knownGroups = (store.dates?.birthdays.map((b) => b.group).toSet().toList() ?? <String>[])..sort();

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
                  existing == null ? 'Novo aniversário' : 'Editar aniversário',
                  style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700),
                ),
                const SizedBox(height: 12),
                if (localError != null) ...[
                  Text(localError!, style: TextStyle(color: Theme.of(ctx).colorScheme.error, fontSize: 13)),
                  const SizedBox(height: 8),
                ],
                TextField(
                  controller: nameCtrl,
                  autofocus: existing == null,
                  decoration: const InputDecoration(labelText: 'Nome'),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: dateCtrl,
                  keyboardType: TextInputType.datetime,
                  decoration: const InputDecoration(
                    labelText: 'Data',
                    hintText: 'DD/MM ou DD/MM/AAAA',
                  ),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: groupCtrl,
                  decoration: const InputDecoration(
                    labelText: 'Grupo',
                    hintText: 'Geral (ou Família, Amigos, Trabalho…)',
                  ),
                ),
                if (knownGroups.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Wrap(spacing: 6, runSpacing: 6, children: [
                    for (final g in knownGroups)
                      SmallChip(
                        label: g,
                        selected: groupCtrl.text.trim() == g,
                        onTap: () => setSheetState(() => groupCtrl.text = g),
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
                              final ok = await store.deleteBirthday(existing.id);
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
                      child: Text('Apagar', style: TextStyle(color: Theme.of(ctx).colorScheme.error)),
                    ),
                  const Spacer(),
                  TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('Cancelar')),
                  const SizedBox(width: 8),
                  FilledButton(
                    style: FilledButton.styleFrom(backgroundColor: c.accent),
                    onPressed: busy
                        ? null
                        : () async {
                            final parsed = _parseBirthdayDate(dateCtrl.text);
                            if (parsed == null) {
                              setSheetState(() => localError = 'Use o formato DD/MM ou DD/MM/AAAA.');
                              return;
                            }
                            setSheetState(() {
                              busy = true;
                              localError = null;
                            });
                            final ok = existing == null
                                ? await store.addBirthday(
                                    name: nameCtrl.text.trim(),
                                    group: groupCtrl.text.trim().isEmpty ? null : groupCtrl.text.trim(),
                                    month: parsed.month,
                                    day: parsed.day,
                                    year: parsed.year,
                                    note: noteCtrl.text.trim().isEmpty ? null : noteCtrl.text.trim(),
                                  )
                                : await store.editBirthday(
                                    existing.id,
                                    name: nameCtrl.text.trim(),
                                    group: groupCtrl.text.trim(),
                                    month: parsed.month,
                                    day: parsed.day,
                                    year: parsed.year ?? 0,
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
