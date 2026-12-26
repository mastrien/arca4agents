import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Board _board([String? sort]) => Board.fromJson({
      'today': '2026-12-22',
      for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: const [],
      'task_sort': ?sort,
    });

class _FakeStore extends ArcaStore {
  final chosen = <String>[];
  _FakeStore() {
    board = _board();
  }

  @override
  Future<bool> setTaskSort(String sort) async {
    chosen.add(sort);
    board = _board(sort);
    notifyListeners();
    return true;
  }
}

void main() {
  testWidgets('a tela Mais troca a ordem das tarefas', (tester) async {
    final store = _FakeStore();
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: ListenableBuilder(listenable: store, builder: (_, _) => MoreScreen(store: store))),
    ));
    Set<String> selected() => tester
        .widget<SegmentedButton<String>>(find.ancestor(of: find.text('Prazo'), matching: find.byType(SegmentedButton<String>)))
        .selected;
    expect(selected(), {'oldest'}); // JSON sem o campo
    await tester.ensureVisible(find.text('Prazo'));
    await tester.tap(find.text('Prazo'));
    await tester.pump();
    expect(store.chosen, ['due']);
    expect(selected(), {'due'});
  });
}
