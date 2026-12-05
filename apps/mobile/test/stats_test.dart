// Gráfico "Concluídas por dia e projeto": num celular estreito, um dia com vários projetos (e
// nomes longos) não estoura o layout, nem nas colunas empilhadas nem no detalhe do dia tocado.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/stats.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

const _today = '2026-12-04';

Map<String, dynamic> _done(int id, String? project) => {
      'id': id,
      'title': 'tarefa $id',
      'status': 'DONE',
      'daily': false,
      'due_date': null,
      'due_label': null,
      'due_state': null,
      'project': project,
      'agent': null,
      'working_agents': <String>[],
      'done_time': '10:00',
    };

/// Store falso: só as concluídas de hoje, uma por projeto (a primeira sem projeto).
class _FakeStore extends ArcaStore {
  final int projects;
  _FakeStore(this.projects);

  @override
  Future<List<HistoryView>> history() async => [];
  @override
  Future<List<StatusSnapshot>> statusSnapshots() async => [];
  @override
  Future<Board> boardAll() async => Board.fromJson({
        'today': _today,
        'shelf': [],
        'cart': [],
        'suggestions': [],
        'projects': [],
        'sessions': [],
        'window_minutes': 10,
        'done': [for (var i = 0; i < projects; i++) _done(i, i == 0 ? null : 'projeto-com-nome-bem-longo-$i')],
      });
  @override
  Future<List<UsageSample>> usageSamples(int days) async => [];
  @override
  Future<List<String>> usageHidden() async => [];
}

void main() {
  for (final projects in [2, 6]) {
    testWidgets('dia com $projects projetos cabe na tela', (tester) async {
      tester.view.physicalSize = const Size(360 * 3, 3000 * 3);
      tester.view.devicePixelRatio = 3;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: StatsScreen(store: _FakeStore(projects))));
      await tester.pumpAndSettle();
      // Colunas empilhadas no topo da escala: os respiros entre as fatias não podem passar da altura.
      expect(tester.takeException(), isNull);

      final hint = find.text('Toque numa coluna para ver os projetos.');
      expect(hint, findsOneWidget);
      final panel = find.ancestor(of: hint, matching: find.byType(Panel)).first;
      await tester.tap(find.descendant(of: panel, matching: find.byType(GestureDetector)).last); // hoje
      await tester.pumpAndSettle();

      expect(find.text('sex, 04/12 · $projects concluídas'), findsOneWidget);
      final inPanel = find.ancestor(of: find.text('sex, 04/12 · $projects concluídas'), matching: find.byType(Panel)).first;
      expect(find.descendant(of: inPanel, matching: find.textContaining('projeto-com-nome-bem-longo-')), findsNWidgets(projects - 1));
      expect(find.descendant(of: inPanel, matching: find.text('sem projeto ')), findsOneWidget);
      // Detalhe com vários projetos e nomes longos: cresce e corta com reticências.
      expect(tester.takeException(), isNull);
    });
  }
}
