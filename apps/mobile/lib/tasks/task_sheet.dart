import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/chips.dart';
import '../ui/common.dart';
import '../ui/dates.dart';
import 'choose_blocker.dart';
import 'move_task.dart';
import 'recurrence.dart';

Future<void> showTaskSheet(BuildContext context, ArcaStore store, {TaskView? task}) {
  final today = DateUtils.dateOnly(DateTime.now());
  final title = TextEditingController(text: task?.title ?? '');
  final notes = TextEditingController(text: task?.notes ?? '');
  String due = task?.dueDate ?? '';
  String? project = task?.project ?? store.project;
  String recurrence = (task?.daily ?? false)
      ? 'daily'
      : (task?.repeatEveryDays != null ? 'periodic' : 'none');
  int repeatDays = task?.repeatEveryDays ?? 15;
  final intervalController = TextEditingController(text: '$repeatDays');
  String? intervalError;
  DateTime repeatStart = () {
    final parsed = task?.repeatAnchor != null
        ? DateTime.tryParse(task!.repeatAnchor!)
        : (task?.dueDate != null ? DateTime.tryParse(task!.dueDate!) : null);
    if (parsed == null) return today;
    final aligned = nextPeriodicOnOrAfter(parsed, repeatDays, today);
    final offset = aligned.difference(today).inDays;
    return (offset >= 0 && offset < repeatDays) ? aligned : DateUtils.dateOnly(parsed);
  }();
  final projects = store.board?.projects ?? [];
  final before = task?.blockers ?? const <Blocker>[];
  final blockers = [...before];

  Future<void> save(BuildContext context, String? status, void Function(void Function()) setState) async {
    if (title.text.trim().isEmpty) return;
    final isDaily = recurrence == 'daily';
    final isPeriodic = recurrence == 'periodic';
    int? parsedInterval;
    if (isPeriodic) {
      final raw = int.tryParse(intervalController.text.trim());
      if (raw == null || raw < 2 || raw > 3650) {
        setState(() => intervalError = 'Informe um número entre 2 e 3650 dias');
        return;
      }
      parsedInterval = raw;
    }
    final messenger = ScaffoldMessenger.maybeOf(context);
    final entersCart = task == null && status != 'SHELF';
    final added = task != null
        ? null
        : await store.addTask(
            title: title.text,
            due: isPeriodic ? null : due,
            project: project,
            daily: isDaily,
            status: status ?? 'CART',
            repeatEveryDays: isPeriodic ? parsedInterval : null,
            repeatAnchor: isPeriodic ? isoDay(repeatStart) : null,
            notes: notes.text.isEmpty ? null : notes.text,
          );
    final ok = task == null
        ? added != null
        : await store.editTask(
            task.id,
            title: title.text,
            due: isPeriodic ? null : due,
            project: project,
            daily: isDaily,
            repeatEveryDays: isPeriodic ? parsedInterval : 0,
            repeatAnchor: isPeriodic ? isoDay(repeatStart) : null,
            // Só vão se mudaram, para não desfazer uma edição feita em outro aparelho.
            notes: notes.text == (task.notes ?? '') ? null : notes.text,
            addBlockers: [for (final b in blockers) if (!before.any((o) => o.id == b.id)) b.id],
            removeBlockers: [for (final b in before) if (!blockers.any((o) => o.id == b.id)) b.id],
          );
    if (ok && context.mounted) Navigator.pop(context);
    if (added != null && entersCart) await warnCartOverflow(messenger, store, added);
  }

  return showModalBottomSheet(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (context) => StatefulBuilder(builder: (context, setState) {
      final c = context.arca;
      final date = parseDue(due);
      final custom = due.isNotEmpty && !['hoje', 'amanhã', '+1w'].contains(due);
      final label = TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: c.text2);
      final validDays = clampRepeatDays(repeatDays);
      final chipCount = validDays <= 60 ? validDays : 31;
      final preview = [
        for (var k = 1; k <= 3; k++) ddmm(DateTime(repeatStart.year, repeatStart.month, repeatStart.day + k * validDays)),
      ].join(' · ');

      void applyInterval(int days) {
        final next = clampRepeatDays(days);
        setState(() {
          repeatDays = next;
          intervalError = null;
          intervalController.text = '$next';
          final offset = repeatStart.difference(today).inDays;
          if (offset < 0 || offset >= next) {
            repeatStart = today;
          }
        });
      }

      return Padding(
        padding: EdgeInsets.fromLTRB(20, 0, 20, MediaQuery.of(context).viewInsets.bottom + 24),
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [
              Expanded(child: Text(task == null ? 'Nova tarefa' : 'Tarefa #${task.id}', style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w600))),
              TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancelar')),
            ]),
            if (task?.agent != null) Text('criada por ${task!.agent}', style: TextStyle(fontSize: 13, color: c.muted)),
            const SizedBox(height: 14),
            Text('Título', style: label),
            const SizedBox(height: 6),
            TextField(controller: title, autofocus: task == null, textCapitalization: TextCapitalization.sentences, style: const TextStyle(fontSize: 16)),
            const SizedBox(height: 18),
            Text('Notas', style: label),
            const SizedBox(height: 6),
            TextField(
              key: const Key('task-notes'),
              controller: notes,
              minLines: 2,
              maxLines: 8,
              maxLength: 4000,
              // O contador só aparece perto do limite.
              buildCounter: (_, {required currentLength, required isFocused, maxLength}) =>
                  currentLength < 3500 ? null : Text('$currentLength/$maxLength', style: TextStyle(fontSize: 12, color: c.muted)),
              textCapitalization: TextCapitalization.sentences,
              style: const TextStyle(fontSize: 15),
            ),
            if (recurrence != 'periodic') ...[
              const SizedBox(height: 18),
              Text.rich(TextSpan(children: [
                const TextSpan(text: 'Prazo'),
                TextSpan(text: ' · só referência', style: TextStyle(fontWeight: FontWeight.w400, color: c.muted)),
              ]), style: label),
              const SizedBox(height: 8),
              Wrap(spacing: 8, runSpacing: 8, children: [
                for (final (value, text) in [('', 'Sem prazo'), ('hoje', 'Hoje'), ('amanhã', 'Amanhã'), ('+1w', 'Em 1 semana')])
                  ChoiceButton(label: text, selected: due == value, onTap: () => setState(() => due = value)),
                ChoiceButton(
                  label: custom && date != null ? '${date.day}/${date.month}' : 'Data',
                  selected: custom,
                  leading: Icon(Icons.calendar_today_outlined, size: 15, color: custom ? c.accent : c.text2),
                  onTap: () async {
                    final picked = await showDatePicker(
                      context: context,
                      initialDate: date ?? today,
                      firstDate: DateTime(today.year - 1),
                      lastDate: DateTime(today.year + 5),
                    );
                    if (picked != null) setState(() => due = isoDay(picked));
                  },
                ),
              ]),
              if (date != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(dueText(date), style: TextStyle(fontSize: 13, color: c.muted))),
            ],
            const SizedBox(height: 18),
            Text('Projeto', style: label),
            const SizedBox(height: 8),
            Wrap(spacing: 8, runSpacing: 8, children: [
              ChoiceButton(label: 'Nenhum', selected: project == null, onTap: () => setState(() => project = null)),
              for (final p in selectableProjects(projects, project)) ChoiceButton(label: p.name, leading: ProjectDot(p.name), selected: project == p.name, onTap: () => setState(() => project = p.name)),
            ]),
            const SizedBox(height: 18),
            Text('Repetição', style: label),
            const SizedBox(height: 8),
            Wrap(spacing: 8, runSpacing: 8, children: [
              ChoiceButton(label: 'Não repete', selected: recurrence == 'none', onTap: () => setState(() => recurrence = 'none')),
              ChoiceButton(label: 'Diária', selected: recurrence == 'daily', onTap: () => setState(() => recurrence = 'daily')),
              ChoiceButton(label: 'Periódica', selected: recurrence == 'periodic', onTap: () => setState(() => recurrence = 'periodic')),
            ]),
            if (recurrence == 'periodic') ...[
              const SizedBox(height: 12),
              Wrap(spacing: 8, runSpacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
                for (final days in repeatPresets)
                  ChoiceButton(label: '${days}d', selected: validDays == days, onTap: () => applyInterval(days)),
              ]),
              const SizedBox(height: 10),
              TextField(
                controller: intervalController,
                keyboardType: TextInputType.number,
                inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                decoration: InputDecoration(
                  labelText: 'Intervalo (dias)',
                  helperText: 'De 2 a 3650 dias (prazo calculado automaticamente)',
                  errorText: intervalError,
                ),
                onChanged: (value) {
                  final parsed = int.tryParse(value);
                  setState(() {
                    if (parsed == null || parsed < 2 || parsed > 3650) {
                      intervalError = 'Informe um número entre 2 e 3650 dias';
                    } else {
                      intervalError = null;
                      repeatDays = parsed;
                      final offset = repeatStart.difference(today).inDays;
                      if (offset < 0 || offset >= repeatDays) {
                        repeatStart = today;
                      }
                    }
                  });
                },
              ),
              const SizedBox(height: 12),
              Row(children: [
                Expanded(child: Text('Quando começa (próximos $validDays dias)', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.text2))),
                if (validDays > 60)
                  TextButton.icon(
                    onPressed: () async {
                      final maxDate = DateTime(today.year, today.month, today.day + validDays - 1);
                      final initial = (!repeatStart.isBefore(today) && !repeatStart.isAfter(maxDate)) ? repeatStart : today;
                      final picked = await showDatePicker(
                        context: context,
                        initialDate: initial,
                        firstDate: today,
                        lastDate: maxDate,
                      );
                      if (picked != null) setState(() => repeatStart = DateUtils.dateOnly(picked));
                    },
                    icon: const Icon(Icons.calendar_today_outlined, size: 15),
                    label: const Text('Escolher data'),
                  ),
              ]),
              const SizedBox(height: 8),
              SizedBox(
                height: 44,
                child: ListView.separated(
                  scrollDirection: Axis.horizontal,
                  itemCount: chipCount,
                  separatorBuilder: (_, _) => const SizedBox(width: 8),
                  itemBuilder: (_, i) {
                    final d = DateTime(today.year, today.month, today.day + i);
                    return ChoiceButton(
                      label: startDayLabel(d, i),
                      selected: DateUtils.isSameDay(repeatStart, d),
                      onTap: () => setState(() => repeatStart = d),
                    );
                  },
                ),
              ),
              const SizedBox(height: 8),
              Text(
                'Começa em ${ddmm(repeatStart)} · Próximas: $preview',
                style: TextStyle(fontSize: 12, color: c.muted),
              ),
            ],
            if (task != null) ...[
              const SizedBox(height: 18),
              Text.rich(TextSpan(children: [
                const TextSpan(text: 'Bloqueada por'),
                TextSpan(text: ' · precisam ser concluídas antes', style: TextStyle(fontWeight: FontWeight.w400, color: c.muted)),
              ]), style: label),
              for (final b in blockers)
                Row(children: [
                  Expanded(
                    child: Text(
                      '#${b.id} ${b.title}${b.done ? ' · concluída' : ''}',
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(fontSize: 15, color: b.done ? c.muted : null),
                    ),
                  ),
                  IconButton(
                    onPressed: () => setState(() => blockers.remove(b)),
                    icon: const Icon(Icons.close, size: 18),
                    tooltip: 'Remover #${b.id}',
                  ),
                ]),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  onPressed: () async {
                    final chosen = await chooseBlocker(context, store, task.id, before, blockers);
                    if (chosen != null) setState(() => blockers.add(chosen));
                  },
                  icon: const Icon(Icons.add, size: 18),
                  label: const Text('Escolher uma tarefa'),
                ),
              ),
            ],
            const SizedBox(height: 18),
            if (task == null)
              Row(children: [
                Expanded(child: OutlinedButton(onPressed: () => save(context, 'SHELF', setState), child: const Text('Na estante'))),
                const SizedBox(width: 8),
                Expanded(child: FilledButton(onPressed: () => save(context, 'CART', setState), child: const Text('No carrinho'))),
              ])
            else
              Row(children: [
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: () async {
                      Navigator.pop(context);
                      await store.deleteTask(task.id);
                    },
                    icon: const Icon(Icons.delete_outline, size: 18),
                    label: const Text('Apagar'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(child: FilledButton(onPressed: () => save(context, null, setState), child: const Text('Salvar'))),
              ]),
          ]),
        ),
      );
    }),
  );
}
