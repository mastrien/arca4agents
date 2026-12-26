// A tela de datas: faixas de prazo, filtros, aniversários por grupo e o que cada toque abre.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.reset);

  Future<ArcaStore> pumpDates(WidgetTester tester, String tab, {Brightness brightness = Brightness.light}) async {
    useTallScreen(tester);
    final store = ArcaStore();
    await store.reload();
    await pumpScreen(
      tester,
      StatefulBuilder(
        builder: (_, setState) => ListenableBuilder(
          listenable: store,
          builder: (_, _) => DatesScreen(store: store, board: store.board!, tab: tab, onTab: (v) => setState(() => tab = v)),
        ),
      ),
      brightness: brightness,
    );
    return store;
  }

  List<Map<String, Object?>> oneInEachRange() => [
        upcoming(1, 'task', 'Conta', -2, project: 'casa'),
        upcoming(2, 'event', 'Consulta', 0, note: 'levar exames'),
        upcoming(3, 'birthday', 'Ana', 5, group: 'Família', age: 30),
        upcoming(4, 'event', 'Vistoria', 20),
        upcoming(5, 'event', 'Viagem', 80),
      ];

  testWidgets('separa as datas por proximidade, com os detalhes de cada uma', (tester) async {
    core.datesJson['upcoming'] = oneInEachRange();
    await pumpDates(tester, 'upcoming');
    for (final section in ['ATRASADOS (1)', 'HOJE (1)', 'PRÓXIMOS 7 DIAS (1)', 'ESTE MÊS (1)', 'MAIS ADIANTE (1)']) {
      expect(find.text(section), findsOneWidget);
    }
    for (final detail in ['casa', 'levar exames', 'Família', 'faz 30 anos']) {
      expect(find.text(detail), findsOneWidget);
    }
  });

  testWidgets('os filtros de prazo e de tipo se combinam', (tester) async {
    core.datesJson['upcoming'] = oneInEachRange();
    await pumpDates(tester, 'upcoming');
    await tapText(tester, 'Até 30d');
    expect(find.text('Viagem'), findsNothing);
    expect(find.text('Vistoria'), findsOneWidget);
    await tapText(tester, 'Eventos');
    expect(find.text('Consulta'), findsOneWidget);
    expect(find.text('Conta'), findsNothing);
    await tapText(tester, 'Até 7d');
    await tapText(tester, 'Tarefas');
    expect(find.text('Conta'), findsOneWidget);
    expect(find.text('Consulta'), findsNothing);
  });

  testWidgets('sem nada para mostrar, explica como cadastrar', (tester) async {
    await pumpDates(tester, 'upcoming');
    expect(find.textContaining('Nenhuma data próxima nesse filtro'), findsOneWidget);
    await tapText(tester, 'Aniversários');
    expect(find.textContaining('Nenhum aniversário cadastrado'), findsOneWidget);
  });

  testWidgets('conclui a tarefa pela lista e abre a edição do evento e do aniversário', (tester) async {
    core.datesJson = {
      'today': '2026-12-22',
      'upcoming': oneInEachRange(),
      'birthdays': [birthday(3, 'Ana', 'Família')],
    };
    await pumpDates(tester, 'upcoming');
    await tester.tap(find.byTooltip('Concluir tarefa'));
    await tester.pumpAndSettle();
    expect(core.sentTo('moveTask'), {'id': 1, 'status': 'DONE'});

    await tapText(tester, 'Consulta');
    expect(find.text('Editar data'), findsOneWidget);
    await tapText(tester, 'Cancelar');
    await tapText(tester, 'Ana');
    expect(find.text('Editar aniversário'), findsOneWidget);
    await tapText(tester, 'Cancelar');
    await tapText(tester, 'Conta');
    expect(find.textContaining('Editar'), findsNothing, reason: 'a tarefa se edita na aba Tarefas');
  });

  testWidgets('aniversários por grupo, por proximidade e filtrados', (tester) async {
    core.datesJson['birthdays'] = [
      birthday(1, 'Ana', 'Família', year: 1997, age: 30, note: 'gosta de chá'),
      birthday(2, 'Beto', 'Amigos', days: 0),
      birthday(3, 'Caio', 'Família'),
    ];
    await pumpDates(tester, 'birthdays', brightness: Brightness.dark);
    expect(find.text('FAMÍLIA (2)'), findsOneWidget);
    expect(find.text('AMIGOS (1)'), findsOneWidget);
    expect(find.text('faz 30 anos · gosta de chá'), findsOneWidget);

    await tapText(tester, 'Por proximidade');
    expect(find.text('FAMÍLIA (2)'), findsNothing);
    expect(find.text('Família'), findsNWidgets(2), reason: 'sem os títulos, o grupo vai na linha');

    await tapText(tester, 'Amigos (1)');
    expect(find.text('Beto'), findsOneWidget);
    expect(find.text('Ana'), findsNothing);
    await tapText(tester, 'Todos (3)');
    await tapText(tester, 'Caio');
    expect(find.text('Editar aniversário'), findsOneWidget);
  });
}
