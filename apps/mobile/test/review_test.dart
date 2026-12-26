import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

class _FakeStore extends ArcaStore {
  final calls = <Object>[];
  final List<String> titles;
  bool ok = true;
  _FakeStore(this.titles, {int notice = 0}) {
    board = Board.fromJson({
      'today': '2026-12-22',
      for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: const [],
      'review_count': notice,
    });
  }

  @override
  Future<List<ReviewItem>?> startReview() async => [
        for (final (i, title) in titles.indexed)
          ReviewItem.fromJson({
            'idle_label': 'sem mudança há 6 semanas',
            'task': {'id': i, 'title': title, 'status': 'SHELF', 'daily': false, 'agent': 'claude', 'working_agents': <String>[]},
          }),
      ];

  Future<bool> _call(Object call) async {
    calls.add(call);
    return ok;
  }

  @override
  Future<bool> keepOnShelf(int id) => _call(('manter', id));
  @override
  Future<bool> moveTask(int id, String status) => _call((status, id));
  @override
  Future<bool> deleteTask(int id) => _call(('apagar', id));
  @override
  Future<CartOverflow?> cartOverflow(int id) async => null;
}

Future<void> _pump(WidgetTester tester, Widget child) async {
  await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: child));
  await tester.pumpAndSettle();
}

Future<void> _tap(WidgetTester tester, String label) async {
  await tester.tap(find.text(label).last);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('mostra uma por vez e aplica cada escolha', (tester) async {
    final store = _FakeStore(['a', 'b', 'c', 'd']);
    await _pump(tester, ReviewScreen(store: store));
    expect(find.text('a'), findsOneWidget);
    expect(find.text('b'), findsNothing);
    expect(find.text('claude'), findsOneWidget);
    expect(find.text('sem mudança há 6 semanas'), findsOneWidget);
    await _tap(tester, 'Manter na estante');
    await _tap(tester, 'Levar ao carrinho');
    await _tap(tester, 'Pular');
    await _tap(tester, 'Apagar');
    await _tap(tester, 'Cancelar');
    expect(store.calls, [('manter', 0), ('CART', 1)], reason: 'apagar pede confirmação');
    expect(find.text('d'), findsOneWidget);
    await _tap(tester, 'Apagar');
    await _tap(tester, 'Apagar');
    expect(store.calls.last, ('apagar', 3));
    expect(find.text('Revisão concluída.'), findsOneWidget);
  });

  testWidgets('se a ação falha, continua na mesma tarefa', (tester) async {
    final store = _FakeStore(['a', 'b'])..ok = false;
    await _pump(tester, ReviewScreen(store: store));
    await _tap(tester, 'Manter na estante');
    expect(find.text('a'), findsOneWidget);
    expect(find.byType(SnackBar), findsOneWidget);
  });

  testWidgets('sem nada para rever, a tela diz isso', (tester) async {
    await _pump(tester, ReviewScreen(store: _FakeStore([])));
    expect(find.text('Nada para rever na estante.'), findsOneWidget);
  });

  for (final notice in [0, 2]) {
    testWidgets('aviso no quadro com $notice', (tester) async {
      final store = _FakeStore(['a'], notice: notice);
      await _pump(
        tester,
        Scaffold(body: TasksScreen(store: store, board: store.board!, list: 'CART', onList: (_) {}, onAttention: () {}, onOpenDates: () {})),
      );
      expect(find.text('2 tarefas paradas na estante'), notice == 0 ? findsNothing : findsOneWidget);
      if (notice == 0) return;
      await _tap(tester, 'Rever');
      expect(find.byType(ReviewScreen), findsOneWidget);
    });
  }
}
