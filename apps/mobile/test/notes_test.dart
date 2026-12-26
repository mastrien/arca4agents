import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

TaskView _task({String? notes}) => TaskView.fromJson({
      'id': 9,
      'title': 'Com contexto',
      'status': 'CART',
      'daily': false,
      'working_agents': <String>[],
      'notes': ?notes,
    });

class _FakeStore extends ArcaStore {
  String? sent = 'nada enviado';

  @override
  Future<bool> editTask(int id,
      {String? title, String? due, String? project, bool? daily, int? repeatEveryDays, String? repeatAnchor, String? notes, List<int> addBlockers = const [], List<int> removeBlockers = const []}) async {
    sent = notes;
    return true;
  }

  @override
  Future<List<HistoryView>> history() async => [
        HistoryView.fromJson({'title': 'Feita', 'daily': false, 'date': '2026-12-20 10:00:00', 'notes': 'guardada'}),
      ];
}

Future<void> _pump(WidgetTester tester, Widget child) =>
    tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: Scaffold(body: child)));

void main() {
  testWidgets('o cartão mostra só o ícone das notas', (tester) async {
    final store = _FakeStore();
    await _pump(tester, TaskCard(store: store, task: _task(notes: 'segredo'), showProject: true));
    expect(find.byIcon(Icons.notes), findsOneWidget);
    expect(find.textContaining('segredo'), findsNothing);
    await _pump(tester, TaskCard(store: store, task: _task(), showProject: true));
    expect(find.byIcon(Icons.notes), findsNothing);
  });

  for (final (name, typed, expected) in [
    ('texto novo', 'a\nb', 'a\nb'),
    ('apagadas', '', ''),
    ('sem mudança, não envia', 'antes', null),
  ]) {
    testWidgets('formulário, notas: $name', (tester) async {
      tester.view.physicalSize = const Size(800, 2000);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final store = _FakeStore();
      await _pump(
        tester,
        Builder(builder: (context) => TextButton(onPressed: () => showTaskSheet(context, store, task: _task(notes: 'antes')), child: const Text('abrir'))),
      );
      await tester.tap(find.text('abrir'));
      await tester.pumpAndSettle();
      final field = find.byKey(const Key('task-notes'));
      expect(tester.widget<TextField>(field).controller!.text, 'antes');
      await tester.enterText(field, typed);
      await tester.tap(find.text('Salvar'));
      await tester.pumpAndSettle();
      expect(store.sent, expected);
    });
  }

  testWidgets('o histórico abre as notas no toque', (tester) async {
    await _pump(tester, HistoryScreen(store: _FakeStore()));
    await tester.pumpAndSettle();
    expect(find.text('guardada'), findsNothing);
    await tester.tap(find.text('Ver notas'));
    await tester.pump();
    expect(find.text('guardada'), findsOneWidget);
  });
}
