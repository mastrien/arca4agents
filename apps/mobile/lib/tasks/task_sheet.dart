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

/// Formulário de tarefa: cria (sem `task`) ou edita.
Future<void> showTaskSheet(BuildContext context, ArcaStore store, {TaskView? task}) => showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      builder: (_) => _TaskSheet(store: store, task: task),
    );

const _invalidInterval = 'Informe um número entre 2 e 3650 dias';

TextStyle _label(ArcaColors c) => TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: c.text2);

class _TaskSheet extends StatefulWidget {
  final ArcaStore store;
  final TaskView? task;

  const _TaskSheet({required this.store, required this.task});

  @override
  State<_TaskSheet> createState() => _TaskSheetState();
}

class _TaskSheetState extends State<_TaskSheet> {
  final _today = DateUtils.dateOnly(DateTime.now());
  late final _title = TextEditingController(text: widget.task?.title ?? '');
  late final _notes = TextEditingController(text: widget.task?.notes ?? '');
  late String _due = widget.task?.dueDate ?? '';
  late String? _project = widget.task?.project ?? widget.store.project;
  late String _recurrence = (widget.task?.daily ?? false) ? 'daily' : (widget.task?.repeatEveryDays != null ? 'periodic' : 'none');
  late int _repeatDays = widget.task?.repeatEveryDays ?? 15;
  late DateTime _repeatStart = _initialRepeatStart();
  late final _interval = TextEditingController(text: '$_repeatDays');
  String? _intervalError;
  // Os projetos e os bloqueios são os da abertura: uma sincronização não mexe no formulário aberto.
  late final _projects = widget.store.board?.projects ?? [];
  late final _before = widget.task?.blockers ?? const <Blocker>[];
  late final _blockers = [..._before];

  @override
  void dispose() {
    _title.dispose();
    _notes.dispose();
    _interval.dispose();
    super.dispose();
  }

  /// A próxima vez da repetição que já existe; numa tarefa sem repetição, o prazo dela ou hoje.
  DateTime _initialRepeatStart() {
    final stored = widget.task?.repeatAnchor ?? widget.task?.dueDate;
    final parsed = stored == null ? null : DateTime.tryParse(stored);
    if (parsed == null) return _today;
    final aligned = nextPeriodicOnOrAfter(parsed, _repeatDays, _today);
    return _startsWithin(aligned, _repeatDays) ? aligned : DateUtils.dateOnly(parsed);
  }

  /// Se `start` cai entre hoje e o fim do primeiro intervalo.
  bool _startsWithin(DateTime start, int days) {
    final offset = start.difference(_today).inDays;
    return offset >= 0 && offset < days;
  }

  /// O intervalo digitado, ou nulo fora de 2 a 3650.
  int? _parseInterval(String text) {
    final days = int.tryParse(text.trim());
    return days == null || days < 2 || days > 3650 ? null : days;
  }

  void _setRepeatDays(int days) {
    _repeatDays = days;
    _intervalError = null;
    if (!_startsWithin(_repeatStart, days)) _repeatStart = _today;
  }

  void _applyInterval(int days) {
    setState(() {
      _setRepeatDays(clampRepeatDays(days));
      _interval.text = '$_repeatDays';
    });
  }

  void _onIntervalChanged(String value) {
    final days = _parseInterval(value);
    setState(() => days == null ? _intervalError = _invalidInterval : _setRepeatDays(days));
  }

  Future<void> _pickDue(DateTime? date) async {
    final picked = await showDatePicker(
      context: context,
      initialDate: date ?? _today,
      firstDate: DateTime(_today.year - 1),
      lastDate: DateTime(_today.year + 5),
    );
    if (picked != null && mounted) setState(() => _due = isoDay(picked));
  }

  Future<void> _pickStart(int validDays) async {
    final maxDate = DateTime(_today.year, _today.month, _today.day + validDays - 1);
    final initial = (!_repeatStart.isBefore(_today) && !_repeatStart.isAfter(maxDate)) ? _repeatStart : _today;
    final picked = await showDatePicker(context: context, initialDate: initial, firstDate: _today, lastDate: maxDate);
    if (picked != null && mounted) setState(() => _repeatStart = DateUtils.dateOnly(picked));
  }

  Future<void> _addBlocker(TaskView task) async {
    final chosen = await chooseBlocker(context, widget.store, task.id, _before, _blockers);
    if (chosen != null && mounted) setState(() => _blockers.add(chosen));
  }

  Future<void> _create(String status) async {
    if (!_validate()) return;
    final store = widget.store;
    final messenger = ScaffoldMessenger.maybeOf(context);
    final isPeriodic = _recurrence == 'periodic';
    final added = await store.addTask(
      title: _title.text,
      due: isPeriodic ? null : _due,
      project: _project,
      daily: _recurrence == 'daily',
      status: status,
      repeatEveryDays: isPeriodic ? _parseInterval(_interval.text) : null,
      repeatAnchor: isPeriodic ? isoDay(_repeatStart) : null,
      notes: _notes.text.isEmpty ? null : _notes.text,
    );
    if (added == null) return;
    if (mounted) Navigator.pop(context);
    if (status != 'SHELF') await warnCartOverflow(messenger, store, added);
  }

  Future<void> _update(TaskView task) async {
    if (!_validate()) return;
    final isPeriodic = _recurrence == 'periodic';
    final ok = await widget.store.editTask(
      task.id,
      title: _title.text,
      due: isPeriodic ? null : _due,
      project: _project,
      daily: _recurrence == 'daily',
      repeatEveryDays: isPeriodic ? _parseInterval(_interval.text) : 0,
      repeatAnchor: isPeriodic ? isoDay(_repeatStart) : null,
      // Só vão se mudaram, para não desfazer uma edição feita em outro aparelho.
      notes: _notes.text == (task.notes ?? '') ? null : _notes.text,
      addBlockers: _idsMissingFrom(_before, _blockers),
      removeBlockers: _idsMissingFrom(_blockers, _before),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  List<int> _idsMissingFrom(List<Blocker> known, List<Blocker> list) => [
        for (final b in list)
          if (!known.any((k) => k.id == b.id)) b.id,
      ];

  bool _validate() {
    if (_title.text.trim().isEmpty) return false;
    if (_recurrence != 'periodic' || _parseInterval(_interval.text) != null) return true;
    setState(() => _intervalError = _invalidInterval);
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final task = widget.task;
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
          Text('Título', style: _label(c)),
          const SizedBox(height: 6),
          TextField(controller: _title, autofocus: task == null, textCapitalization: TextCapitalization.sentences, style: const TextStyle(fontSize: 16)),
          const SizedBox(height: 18),
          Text('Notas', style: _label(c)),
          const SizedBox(height: 6),
          TextField(
            key: const Key('task-notes'),
            controller: _notes,
            minLines: 2,
            maxLines: 8,
            maxLength: 4000,
            // O contador só aparece perto do limite.
            buildCounter: (_, {required currentLength, required isFocused, maxLength}) =>
                currentLength < 3500 ? null : Text('$currentLength/$maxLength', style: TextStyle(fontSize: 12, color: c.muted)),
            textCapitalization: TextCapitalization.sentences,
            style: const TextStyle(fontSize: 15),
          ),
          if (_recurrence != 'periodic') ..._dueSection(c),
          const SizedBox(height: 18),
          Text('Projeto', style: _label(c)),
          const SizedBox(height: 8),
          Wrap(spacing: 8, runSpacing: 8, children: [
            ChoiceButton(label: 'Nenhum', selected: _project == null, onTap: () => setState(() => _project = null)),
            for (final p in selectableProjects(_projects, _project)) ChoiceButton(label: p.name, leading: ProjectDot(p.name), selected: _project == p.name, onTap: () => setState(() => _project = p.name)),
          ]),
          const SizedBox(height: 18),
          Text('Repetição', style: _label(c)),
          const SizedBox(height: 8),
          Wrap(spacing: 8, runSpacing: 8, children: [
            ChoiceButton(label: 'Não repete', selected: _recurrence == 'none', onTap: () => setState(() => _recurrence = 'none')),
            ChoiceButton(label: 'Diária', selected: _recurrence == 'daily', onTap: () => setState(() => _recurrence = 'daily')),
            ChoiceButton(label: 'Periódica', selected: _recurrence == 'periodic', onTap: () => setState(() => _recurrence = 'periodic')),
          ]),
          if (_recurrence == 'periodic') ..._periodicSection(c),
          if (task != null) ..._blockersSection(c, task),
          const SizedBox(height: 18),
          if (task == null) _createButtons() else _editButtons(task),
        ]),
      ),
    );
  }

  List<Widget> _dueSection(ArcaColors c) {
    final date = parseDue(_due);
    final custom = _due.isNotEmpty && !['hoje', 'amanhã', '+1w'].contains(_due);
    return [
      const SizedBox(height: 18),
      Text.rich(TextSpan(children: [
        const TextSpan(text: 'Prazo'),
        TextSpan(text: ' · só referência', style: TextStyle(fontWeight: FontWeight.w400, color: c.muted)),
      ]), style: _label(c)),
      const SizedBox(height: 8),
      Wrap(spacing: 8, runSpacing: 8, children: [
        for (final (value, text) in [('', 'Sem prazo'), ('hoje', 'Hoje'), ('amanhã', 'Amanhã'), ('+1w', 'Em 1 semana')])
          ChoiceButton(label: text, selected: _due == value, onTap: () => setState(() => _due = value)),
        ChoiceButton(
          label: custom && date != null ? '${date.day}/${date.month}' : 'Data',
          selected: custom,
          leading: Icon(Icons.calendar_today_outlined, size: 15, color: custom ? c.accent : c.text2),
          onTap: () => _pickDue(date),
        ),
      ]),
      if (date != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(dueText(date), style: TextStyle(fontSize: 13, color: c.muted))),
    ];
  }

  List<Widget> _periodicSection(ArcaColors c) {
    final validDays = clampRepeatDays(_repeatDays);
    final chipCount = validDays <= 60 ? validDays : 31;
    final preview = [
      for (var k = 1; k <= 3; k++) ddmm(DateTime(_repeatStart.year, _repeatStart.month, _repeatStart.day + k * validDays)),
    ].join(' · ');
    return [
      const SizedBox(height: 12),
      Wrap(spacing: 8, runSpacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
        for (final days in repeatPresets)
          ChoiceButton(label: '${days}d', selected: validDays == days, onTap: () => _applyInterval(days)),
      ]),
      const SizedBox(height: 10),
      TextField(
        controller: _interval,
        keyboardType: TextInputType.number,
        inputFormatters: [FilteringTextInputFormatter.digitsOnly],
        decoration: InputDecoration(
          labelText: 'Intervalo (dias)',
          helperText: 'De 2 a 3650 dias (prazo calculado automaticamente)',
          errorText: _intervalError,
        ),
        onChanged: _onIntervalChanged,
      ),
      const SizedBox(height: 12),
      Row(children: [
        Expanded(child: Text('Quando começa (próximos $validDays dias)', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.text2))),
        if (validDays > 60)
          TextButton.icon(
            onPressed: () => _pickStart(validDays),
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
            final d = DateTime(_today.year, _today.month, _today.day + i);
            return ChoiceButton(
              label: startDayLabel(d, i),
              selected: DateUtils.isSameDay(_repeatStart, d),
              onTap: () => setState(() => _repeatStart = d),
            );
          },
        ),
      ),
      const SizedBox(height: 8),
      Text(
        'Começa em ${ddmm(_repeatStart)} · Próximas: $preview',
        style: TextStyle(fontSize: 12, color: c.muted),
      ),
    ];
  }

  List<Widget> _blockersSection(ArcaColors c, TaskView task) => [
        const SizedBox(height: 18),
        Text.rich(TextSpan(children: [
          const TextSpan(text: 'Bloqueada por'),
          TextSpan(text: ' · precisam ser concluídas antes', style: TextStyle(fontWeight: FontWeight.w400, color: c.muted)),
        ]), style: _label(c)),
        for (final b in _blockers)
          Row(children: [
            Expanded(
              child: Text(
                '#${b.id} ${b.title}${b.done ? ' · concluída' : ''}',
                overflow: TextOverflow.ellipsis,
                style: TextStyle(fontSize: 15, color: b.done ? c.muted : null),
              ),
            ),
            IconButton(
              onPressed: () => setState(() => _blockers.remove(b)),
              icon: const Icon(Icons.close, size: 18),
              tooltip: 'Remover #${b.id}',
            ),
          ]),
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton.icon(
            onPressed: () => _addBlocker(task),
            icon: const Icon(Icons.add, size: 18),
            label: const Text('Escolher uma tarefa'),
          ),
        ),
      ];

  Widget _createButtons() => Row(children: [
        Expanded(child: OutlinedButton(onPressed: () => _create('SHELF'), child: const Text('Na estante'))),
        const SizedBox(width: 8),
        Expanded(child: FilledButton(onPressed: () => _create('CART'), child: const Text('No carrinho'))),
      ]);

  Widget _editButtons(TaskView task) => Row(children: [
        Expanded(
          child: OutlinedButton.icon(
            onPressed: () async {
              Navigator.pop(context);
              await widget.store.deleteTask(task.id);
            },
            icon: const Icon(Icons.delete_outline, size: 18),
            label: const Text('Apagar'),
          ),
        ),
        const SizedBox(width: 8),
        Expanded(child: FilledButton(onPressed: () => _update(task), child: const Text('Salvar'))),
      ]);
}
