import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

String _dm(DateTime d) => '${d.day.toString().padLeft(2, '0')}/${d.month.toString().padLeft(2, '0')}';

void main() {
  testWidgets('TaskCard e DoneRow exibem rótulo periódico e próxima data', (tester) async {
    final store = ArcaStore();
    final cartTask = TaskView.fromJson({
      'id': 10,
      'title': 'Trocar filtro',
      'status': 'CART',
      'daily': false,
      'due_date': '2026-12-22',
      'due_label': 'em 3 dias',
      'due_state': 'upcoming',
      'project': null,
      'agent': null,
      'working_agents': <String>[],
      'done_time': null,
      'streak': 0,
      'repeat_every_days': 15,
      'repeat_anchor': '2026-12-22',
      'repeat_label': 'a cada 15 dias',
      'next_repeat_date': null,
    });
    final doneTask = TaskView.fromJson({
      'id': 11,
      'title': 'Limpar filtro',
      'status': 'DONE',
      'daily': false,
      'due_date': '2026-12-22',
      'due_label': 'em 3 dias',
      'due_state': 'upcoming',
      'project': null,
      'agent': null,
      'working_agents': <String>[],
      'done_time': '09:00',
      'streak': 0,
      'repeat_every_days': 15,
      'repeat_anchor': '2026-12-22',
      'repeat_label': 'a cada 15 dias',
      'next_repeat_date': '06/01/2027',
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: Column(children: [
          TaskCard(store: store, task: cartTask, showProject: false),
          DoneRow(store: store, task: doneTask, showProject: false),
        ]),
      ),
    ));

    expect(find.byIcon(Icons.event_repeat), findsOneWidget);
    expect(find.text('a cada 15 dias'), findsOneWidget);
    expect(find.textContaining('a cada 15 dias · próxima em 06/01/2027'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('showTaskSheet mostra range dos próximos 15 dias e recalcula prévia', (tester) async {
    final store = ArcaStore();
    final today = DateUtils.dateOnly(DateTime.now());
    final day4 = DateTime(today.year, today.month, today.day + 3);
    final next1 = DateTime(day4.year, day4.month, day4.day + 15);
    final next2 = DateTime(day4.year, day4.month, day4.day + 30);

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: Builder(
          builder: (context) => ElevatedButton(
            onPressed: () => showTaskSheet(context, store),
            child: const Text('Abrir'),
          ),
        ),
      ),
    ));

    await tester.tap(find.text('Abrir'));
    await tester.pumpAndSettle();

    await tester.ensureVisible(find.text('Periódica'));
    await tester.tap(find.text('Periódica'));
    await tester.pumpAndSettle();

    expect(find.text('Quando começa (próximos 15 dias)'), findsOneWidget);
    expect(find.textContaining('Hoje · ${_dm(today)}'), findsOneWidget);
    expect(find.textContaining('Amanhã · ${_dm(DateTime(today.year, today.month, today.day + 1))}'), findsOneWidget);
    // Campo manual de prazo fica oculto quando periódica.
    expect(find.text('Sem prazo'), findsNothing);

    final day4Finder = find.textContaining(_dm(day4));
    await tester.ensureVisible(find.byType(ListView).last);
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(
      day4Finder,
      120,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    await tester.ensureVisible(day4Finder.first);
    await tester.pumpAndSettle();
    await tester.tap(day4Finder.first);
    await tester.pumpAndSettle();

    expect(
      find.textContaining('Começa em ${_dm(day4)} · Próximas: ${_dm(next1)} · ${_dm(next2)}'),
      findsOneWidget,
    );

    // Intervalo inválido mostra erro explícito em vez de salvar 2 dias silenciosamente.
    await tester.ensureVisible(find.byType(TextField).last);
    await tester.enterText(find.byType(TextField).last, '1');
    await tester.pumpAndSettle();
    expect(find.text('Informe um número entre 2 e 3650 dias'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
