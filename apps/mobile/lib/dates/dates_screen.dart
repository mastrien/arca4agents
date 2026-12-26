import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../tasks/board_actions.dart';
import '../theme.dart';
import '../ui/chips.dart';
import '../ui/common.dart';
import 'birthday_sheet.dart';
import 'date_rows.dart';
import 'tracked_date_sheet.dart';

class DatesScreen extends StatefulWidget {
  final ArcaStore store;
  final Board board;
  final String tab;
  final ValueChanged<String> onTab;

  const DatesScreen({
    super.key,
    required this.store,
    required this.board,
    required this.tab,
    required this.onTab,
  });

  @override
  State<DatesScreen> createState() => _DatesScreenState();
}

class _DatesScreenState extends State<DatesScreen> {
  int? _horizonDays;
  String _kindFilter = 'all';
  String _groupFilter = '';
  bool _byDate = false;

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final overview = widget.store.dates;

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(16, 10, 6, 10),
        child: Row(children: [
          const Text('Datas', style: TextStyle(fontSize: 19, fontWeight: FontWeight.w700)),
          const Spacer(),
          SyncButton(store: widget.store),
        ]),
      ),
      Padding(
        padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
        child: Container(
          padding: const EdgeInsets.all(4),
          decoration: BoxDecoration(color: c.recessed, borderRadius: BorderRadius.circular(12)),
          child: Row(children: [
            for (final (key, label) in [('upcoming', 'Próximas datas'), ('birthdays', 'Aniversários')])
              Expanded(
                child: GestureDetector(
                  onTap: () => widget.onTab(key),
                  child: AnimatedContainer(
                    duration: const Duration(milliseconds: 150),
                    height: 38,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: widget.tab == key ? c.surface : Colors.transparent,
                      borderRadius: BorderRadius.circular(9),
                      boxShadow: widget.tab == key
                          ? [BoxShadow(color: Colors.black.withValues(alpha: 0.06), blurRadius: 2, offset: const Offset(0, 1))]
                          : null,
                    ),
                    child: Text(
                      label,
                      style: TextStyle(
                        fontSize: 13,
                        fontWeight: widget.tab == key ? FontWeight.w600 : FontWeight.w500,
                        color: widget.tab == key ? c.text : c.muted,
                      ),
                    ),
                  ),
                ),
              ),
          ]),
        ),
      ),
      Expanded(
        child: overview == null
            ? const Center(child: CircularProgressIndicator())
            : widget.tab == 'upcoming'
                ? _buildUpcoming(context, overview)
                : _buildBirthdays(context, overview),
      ),
    ]);
  }

  Widget _buildUpcoming(BuildContext context, DatesOverview overview) {
    final c = context.arca;
    final filtered = overview.upcoming.where((item) {
      if (_horizonDays != null && item.daysUntil > _horizonDays!) return false;
      if (_kindFilter != 'all' && item.kind != _kindFilter) return false;
      return true;
    }).toList();

    final buckets = <(String, bool Function(int))>[
      ('ATRASADOS', (d) => d < 0),
      ('HOJE', (d) => d == 0),
      ('PRÓXIMOS 7 DIAS', (d) => d >= 1 && d <= 7),
      ('ESTE MÊS', (d) => d >= 8 && d <= 30),
      ('MAIS ADIANTE', (d) => d > 30),
    ];

    final sections = [
      for (final (title, pred) in buckets)
        if (filtered.any((i) => pred(i.daysUntil)))
          (title, filtered.where((i) => pred(i.daysUntil)).toList()),
    ];

    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 0, 16, 96),
      children: [
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(children: [
            for (final (days, label) in [(null, 'Tudo'), (7, 'Até 7d'), (30, 'Até 30d'), (90, 'Até 90d')]) ...[
              SmallChip(
                label: label,
                selected: _horizonDays == days,
                onTap: () => setState(() => _horizonDays = days),
              ),
              const SizedBox(width: 6),
            ],
            const SizedBox(width: 6),
            for (final (kind, label) in [('all', 'Todos'), ('event', 'Eventos'), ('task', 'Tarefas'), ('birthday', 'Aniv.')]) ...[
              SmallChip(
                label: label,
                selected: _kindFilter == kind,
                onTap: () => setState(() => _kindFilter = kind),
              ),
              const SizedBox(width: 6),
            ],
          ]),
        ),
        const SizedBox(height: 12),
        if (sections.isEmpty)
          Panel(
            padding: const EdgeInsets.all(20),
            child: Text(
              'Nenhuma data próxima nesse filtro. Use + para cadastrar um evento.',
              textAlign: TextAlign.center,
              style: TextStyle(color: c.muted, fontSize: 13),
            ),
          )
        else
          for (final (title, items) in sections) ...[
            Padding(
              padding: const EdgeInsets.only(top: 6, bottom: 6, left: 4),
              child: Text(
                '$title (${items.length})',
                style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, letterSpacing: 0.6, color: c.muted),
              ),
            ),
            Panel(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: Column(children: [
                for (var i = 0; i < items.length; i++) ...[
                  if (i > 0) Divider(height: 1, color: c.lineSoft),
                  UpcomingRow(
                    item: items[i],
                    onTap: () {
                      final item = items[i];
                      if (item.kind == 'event') {
                        showTrackedDateSheet(context, widget.store, existing: item);
                      } else if (item.kind == 'birthday') {
                        final b = overview.birthdays.where((x) => x.id == item.id).firstOrNull;
                        if (b != null) showBirthdaySheet(context, widget.store, existing: b);
                      }
                    },
                    onCompleteTask: items[i].kind == 'task'
                        ? () => widget.store.moveTask(items[i].id, 'DONE')
                        : null,
                  ),
                ],
              ]),
            ),
            const SizedBox(height: 8),
          ],
      ],
    );
  }

  Widget _buildBirthdays(BuildContext context, DatesOverview overview) {
    final c = context.arca;
    final counts = <String, int>{};
    for (final b in overview.birthdays) {
      counts[b.group] = (counts[b.group] ?? 0) + 1;
    }
    final groups = counts.entries.toList()..sort((a, b) => a.key.compareTo(b.key));
    final visible = _groupFilter.isEmpty
        ? overview.birthdays
        : overview.birthdays.where((b) => b.group == _groupFilter).toList();

    final byGroup = <String, List<BirthdayView>>{};
    for (final b in visible) {
      byGroup.putIfAbsent(b.group, () => []).add(b);
    }
    final groupSections = byGroup.entries.toList()..sort((a, b) => a.key.compareTo(b.key));

    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 0, 16, 96),
      children: [
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(children: [
            SmallChip(
              label: 'Todos (${overview.birthdays.length})',
              selected: _groupFilter.isEmpty,
              onTap: () => setState(() => _groupFilter = ''),
            ),
            for (final entry in groups) ...[
              const SizedBox(width: 6),
              SmallChip(
                label: '${entry.key} (${entry.value})',
                selected: _groupFilter == entry.key,
                onTap: () => setState(() => _groupFilter = entry.key),
              ),
            ],
          ]),
        ),
        const SizedBox(height: 10),
        Row(children: [
          SmallChip(
            label: 'Por grupo',
            selected: !_byDate,
            onTap: () => setState(() => _byDate = false),
          ),
          const SizedBox(width: 6),
          SmallChip(
            label: 'Por proximidade',
            selected: _byDate,
            onTap: () => setState(() => _byDate = true),
          ),
        ]),
        const SizedBox(height: 12),
        if (visible.isEmpty)
          Panel(
            padding: const EdgeInsets.all(20),
            child: Text(
              'Nenhum aniversário cadastrado. Use + para adicionar.',
              textAlign: TextAlign.center,
              style: TextStyle(color: c.muted, fontSize: 13),
            ),
          )
        else if (_byDate)
          Panel(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Column(children: [
              for (var i = 0; i < visible.length; i++) ...[
                if (i > 0) Divider(height: 1, color: c.lineSoft),
                BirthdayRow(
                  item: visible[i],
                  showGroup: true,
                  onTap: () => showBirthdaySheet(context, widget.store, existing: visible[i]),
                ),
              ],
            ]),
          )
        else
          for (final entry in groupSections) ...[
            Padding(
              padding: const EdgeInsets.only(top: 6, bottom: 6, left: 4),
              child: Text(
                '${entry.key.toUpperCase()} (${entry.value.length})',
                style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, letterSpacing: 0.6, color: c.muted),
              ),
            ),
            Panel(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: Column(children: [
                for (var i = 0; i < entry.value.length; i++) ...[
                  if (i > 0) Divider(height: 1, color: c.lineSoft),
                  BirthdayRow(
                    item: entry.value[i],
                    showGroup: false,
                    onTap: () => showBirthdaySheet(context, widget.store, existing: entry.value[i]),
                  ),
                ],
              ]),
            ),
            const SizedBox(height: 8),
          ],
      ],
    );
  }
}
