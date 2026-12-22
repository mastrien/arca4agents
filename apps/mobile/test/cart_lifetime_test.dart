import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

TaskView _task({String? expired}) => TaskView.fromJson({
      'id': 9,
      'title': 'Parada',
      'status': 'CART',
      'daily': false,
      'working_agents': <String>[],
      'expired_label': ?expired,
    });

class _FakeStore extends ArcaStore {
  final calls = <Object?>[];
  _FakeStore([int? lifetime]) {
    board = _board(lifetime);
  }

  static Board _board(int? lifetime, [bool auto = false]) => Board.fromJson({
        'today': '2026-12-22',
        for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: const [],
        'cart_lifetime': ?lifetime,
        if (auto) 'cart_auto_return': true,
      });

  @override
  Future<bool> moveTask(int id, String status) async {
    calls.add((id, status));
    return true;
  }

  @override
  Future<bool> keepTask(int id) async {
    calls.add(('mais dias', id));
    return true;
  }

  @override
  Future<bool> setCartLifetime(int? days) async {
    calls.add(days);
    board = _board(days);
    notifyListeners();
    return true;
  }

  @override
  Future<String?> setCartAutoReturn(bool enabled) async {
    calls.add(enabled);
    board = _board(board!.cartLifetime, enabled);
    notifyListeners();
    return enabled ? '3 tarefas já passaram do prazo' : null;
  }
}

Future<void> _pump(WidgetTester tester, ArcaStore store, Widget Function() child) => tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: ListenableBuilder(listenable: store, builder: (_, _) => child())),
    ));

void main() {
  for (final (option, call) in [
    ('Concluir', (9, 'DONE')),
    ('Devolver à estante', (9, 'SHELF')),
    ('Mais dias', ('mais dias', 9)),
  ]) {
    testWidgets('a marca de vencida oferece: $option', (tester) async {
      final store = _FakeStore(5);
      await _pump(tester, store, () => TaskCard(store: store, task: _task(expired: 'há 6 dias no carrinho'), showProject: true));
      final mark = find.text('há 6 dias no carrinho');
      expect(tester.widget<Text>(mark).style!.color, arcaTheme(Brightness.light).colorScheme.error);
      await tester.tap(mark);
      await tester.pumpAndSettle();
      await tester.tap(find.text(option));
      await tester.pumpAndSettle();
      expect(store.calls, [call]);
    });
  }

  testWidgets('sem vencer, o cartão não tem marca', (tester) async {
    final store = _FakeStore(5);
    await _pump(tester, store, () => TaskCard(store: store, task: _task(), showProject: true));
    expect(find.textContaining('no carrinho'), findsNothing);
  });

  testWidgets('a tela Mais liga o prazo e a devolução automática, com o aviso', (tester) async {
    tester.view.physicalSize = const Size(800 * 3, 1600 * 3);
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final store = _FakeStore();
    await _pump(tester, store, () => MoreScreen(store: store));
    expect(find.text('Devolver sozinha à estante'), findsNothing, reason: 'só com o prazo ligado');
    final row = find.ancestor(of: find.text('Desligado').last, matching: find.byType(Row)).first;
    await tester.tap(find.descendant(of: row, matching: find.byType(Switch)));
    await tester.pump();
    expect(find.text('7 dias'), findsOneWidget);
    await tester.tap(find.byTooltip('Aumentar o prazo'));
    await tester.pump();
    await tester.tap(find.text('Devolver sozinha à estante'));
    await tester.pumpAndSettle();
    expect(find.text('3 tarefas já passaram do prazo'), findsOneWidget);
    expect(store.calls, [7, 8, true]);
  });
}
