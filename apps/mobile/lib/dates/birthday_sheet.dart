import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../ui/chips.dart';
import 'date_form_sheet.dart';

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

  Future<bool> save() {
    final date = _parseBirthdayDate(dateCtrl.text)!; // `validate` já conferiu
    final name = nameCtrl.text.trim(), group = groupCtrl.text.trim(), note = noteCtrl.text.trim();
    if (existing == null) {
      return store.addBirthday(
        name: name,
        group: group.isEmpty ? null : group,
        month: date.month,
        day: date.day,
        year: date.year,
        note: note.isEmpty ? null : note,
      );
    }
    // Na edição, vazio e 0 apagam o valor que havia.
    return store.editBirthday(existing.id, name: name, group: group, month: date.month, day: date.day, year: date.year ?? 0, note: note);
  }

  return showDateFormSheet(
    context,
    store: store,
    title: existing == null ? 'Novo aniversário' : 'Editar aniversário',
    validate: () => _parseBirthdayDate(dateCtrl.text) == null ? 'Use o formato DD/MM ou DD/MM/AAAA.' : null,
    onSave: save,
    onDelete: existing == null ? null : () => store.deleteBirthday(existing.id),
    fields: (context, setState) => [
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
              onTap: () => setState(() => groupCtrl.text = g),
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
