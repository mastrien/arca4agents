import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/agents/attention_cards.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Board _board({int? count, int? limit}) => Board.fromJson({
      'today': '2026-12-22',
      for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: const [],
      'cart_count': ?count,
      'cart_limit': ?limit,
    });

final _task = TaskView.fromJson({
  'id': 9,
  'title': 'Nova',
  'status': 'SHELF',
  'daily': false,
  'working_agents': <String>[],
});

class _FakeStore extends ArcaStore {
  final limits = <int?>[];
  final moves = <(int, String)>[];
  final checked = <int>[];
  CartOverflow? overflow;
  bool approves = true;
  _FakeStore({int? count, int? limit}) {
    board = _board(count: count, limit: limit);
  }

  @override
  Future<bool> setCartLimit(int? limit) async {
    limits.add(limit);
    board = _board(limit: limit);
    notifyListeners();
    return true;
  }

  @override
  Future<bool> moveTask(int id, String status) async {
    moves.add((id, status));
    return true;
  }

  @override
  Future<bool> approve(int id) async => approves;

  @override
  Future<CartOverflow?> cartOverflow(int id) async {
    checked.add(id);
    return overflow;
  }
}

Future<void> _pump(WidgetTester tester, ArcaStore store, Widget Function() child) => tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: ListenableBuilder(listenable: store, builder: (_, _) => child())),
    ));

Widget _tasks(ArcaStore store) =>
    TasksScreen(store: store, board: store.board!, list: 'CART', onList: (_) {}, onAttention: () {}, onOpenDates: () {});

/// Cor do trecho [text] dentro de um `Text.rich`; nulo se ele não aparece.
Color? _colorOf(WidgetTester tester, String text) {
  Color? found;
  for (final rich in tester.widgetList<RichText>(find.byType(RichText))) {
    rich.text.visitChildren((span) {
      if (span is TextSpan && span.text == text) found = span.style?.color;
      return true;
    });
  }
  return found;
}

void main() {
  testWidgets('a contagem usa o carrinho inteiro e fica vermelha só acima do limite', (tester) async {
    await _pump(tester, _FakeStore(count: 7, limit: 7), () => _tasks(_FakeStore(count: 7, limit: 7)));
    final error = arcaTheme(Brightness.light).colorScheme.error;
    expect(_colorOf(tester, '7/7'), isNotNull);
    expect(_colorOf(tester, '7/7'), isNot(error));
    await _pump(tester, _FakeStore(), () => _tasks(_FakeStore(count: 8, limit: 7)));
    expect(_colorOf(tester, '8/7'), error);
    // Sem limite (ou com um JSON sem os campos), continua o tamanho da lista.
    await _pump(tester, _FakeStore(), () => _tasks(_FakeStore()));
    expect(_colorOf(tester, '0'), isNotNull);
  });

  testWidgets('a tela Mais liga, ajusta e desliga o limite', (tester) async {
    final store = _FakeStore();
    await _pump(tester, store, () => MoreScreen(store: store));
    final off = find.text('Desligado').first; // o limite vem antes do tempo de vida
    await tester.ensureVisible(off);
    final row = find.ancestor(of: off, matching: find.byType(Row)).first;
    await tester.tap(find.descendant(of: row, matching: find.byType(Switch)));
    await tester.pump();
    expect(find.text('7 tarefas'), findsOneWidget);
    await tester.tap(find.byTooltip('Aumentar o limite'));
    await tester.pump();
    await tester.tap(find.byTooltip('Diminuir o limite'));
    await tester.pump();
    final on = find.ancestor(of: find.text('7 tarefas'), matching: find.byType(Row)).first;
    await tester.tap(find.descendant(of: on, matching: find.byType(Switch)));
    await tester.pump();
    expect(store.limits, [7, 8, 7, null]);
  });

  testWidgets('acima do limite, o aviso devolve a mais antiga e mantém o desfazer', (tester) async {
    final store = _FakeStore()
      ..overflow = CartOverflow.fromJson({'message': 'Carrinho com 8 tarefas, e o limite é 7.', 'task_id': 3, 'task_title': 'Antiga'});
    late BuildContext context;
    await _pump(tester, store, () => Builder(builder: (c) {
          context = c;
          return const SizedBox();
        }));

    moveWithUndo(context, store, _task, 'CART');
    await tester.pumpAndSettle();
    expect(find.text('Carrinho com 8 tarefas, e o limite é 7.'), findsOneWidget);
    expect(find.text('Desfazer'), findsOneWidget);
    await tester.tap(find.text('Devolver “Antiga” à estante'));
    await tester.pumpAndSettle();
    expect(store.moves, [(9, 'CART'), (3, 'SHELF')]);

    store.overflow = null;
    moveWithUndo(context, store, _task, 'CART');
    await tester.pumpAndSettle();
    expect(find.textContaining('Devolver'), findsNothing);
  });

  testWidgets('aprovar uma ida ao carrinho cheio também avisa', (tester) async {
    final store = _FakeStore()
      ..overflow = CartOverflow.fromJson({'message': 'Carrinho com 8 tarefas, e o limite é 7.', 'task_id': 3, 'task_title': 'Antiga'});
    Map<String, dynamic> suggestion(int id, {bool? entersCart}) => {
          'id': id,
          'task_id': id + 10,
          'task_title': 'Tarefa $id',
          'agent': 'codex',
          'summary': 'mudar',
          'reason': null,
          'notes': null,
          'enters_cart': ?entersCart,
          'created_label': 'agora',
        };
    // Sem o campo (JSON antigo), não confere nada.
    await _pump(tester, store, () => SuggestionCard(store: store, suggestion: SuggestionView.fromJson(suggestion(1))));
    await tester.tap(find.text('Aprovar'));
    await tester.pumpAndSettle();
    expect(store.checked, isEmpty);

    // A aprovação falhou: a tarefa não foi ao carrinho.
    store.approves = false;
    await _pump(tester, store, () => SuggestionCard(store: store, suggestion: SuggestionView.fromJson(suggestion(3, entersCart: true))));
    await tester.tap(find.text('Aprovar'));
    await tester.pumpAndSettle();
    expect(store.checked, isEmpty);

    store.approves = true;
    await _pump(tester, store, () => SuggestionCard(store: store, suggestion: SuggestionView.fromJson(suggestion(2, entersCart: true))));
    await tester.tap(find.text('Aprovar'));
    await tester.pumpAndSettle();
    expect(store.checked, [12]);
    expect(find.text('Carrinho com 8 tarefas, e o limite é 7.'), findsOneWidget);
  });
}
