import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _task(
  int id,
  String title, {
  String status = 'CART',
  bool daily = false,
  int streak = 0,
  String? doneTime,
}) => {
      'id': id,
      'title': title,
      'status': status,
      'daily': daily,
      'due_date': null,
      'due_label': null,
      'due_state': null,
      'project': null,
      'agent': null,
      'working_agents': <String>[],
      'done_time': doneTime,
      'streak': streak,
    };

void main() {
  testWidgets('diárias exibem ícone de fogo com contador de sequência e comuns não', (tester) async {
    final store = ArcaStore();
    final board = Board.fromJson({
      'today': '2026-12-19',
      'shelf': [],
      'cart': [
        _task(2, 'Beber água', daily: true, streak: 5),
        _task(3, 'Ler 10 páginas', daily: true, streak: 0),
        _task(1, 'Comprar café', daily: false, streak: 0),
      ],
      'done': [
        _task(4, 'Alongar', status: 'DONE', daily: true, streak: 3, doneTime: '08:30'),
      ],
      'sessions': [],
      'suggestions': [],
      'projects': [],
      'window_minutes': 10,
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: TasksScreen(
          store: store,
          board: board,
          list: 'CART',
          onList: (_) {},
          onAttention: () {},
          onOpenDates: () {},
        ),
      ),
    ));

    // Apenas as 2 diárias do carrinho têm o ícone de fogo.
    expect(find.byIcon(Icons.local_fire_department_rounded), findsNWidgets(2));
    expect(find.text('5'), findsOneWidget);
    expect(find.text('0'), findsOneWidget);

    // Ordem vinda do board é respeitada (diárias no topo).
    final aguaY = tester.getTopLeft(find.text('Beber água')).dy;
    final lerY = tester.getTopLeft(find.text('Ler 10 páginas')).dy;
    final cafeY = tester.getTopLeft(find.text('Comprar café')).dy;
    expect(aguaY, lessThan(lerY));
    expect(lerY, lessThan(cafeY));
    expect(tester.takeException(), isNull);

    // DoneRow também exibe o ícone de fogo e a sequência.
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: DoneRow(store: store, task: board.done.first, showProject: false),
      ),
    ));
    expect(find.byIcon(Icons.local_fire_department_rounded), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  test('TaskView usa 0 quando campo streak não vem no JSON', () {
    final t = TaskView.fromJson({
      'id': 1,
      'title': 'Antiga',
      'status': 'CART',
      'daily': true,
      'due_date': null,
      'due_label': null,
      'due_state': null,
      'project': null,
      'agent': null,
      'working_agents': <String>[],
      'done_time': null,
    });
    expect(t.streak, 0);
  });
}
