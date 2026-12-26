// O formulário de tarefa: prazo, repetição e para onde a tarefa vai.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.reset);

  Future<void> openSheet(WidgetTester tester, {Map<String, Object?>? task}) async {
    useTallScreen(tester);
    core.boardJson['projects'] = [project('casa')];
    final store = ArcaStore();
    await store.reload();
    await openFrom(tester, (context) => showTaskSheet(context, store, task: task == null ? null : TaskView.fromJson(task)));
  }

  Future<void> fillTitle(WidgetTester tester, String title) => tester.enterText(find.byType(TextField).first, title);

  testWidgets('cria na estante com prazo e projeto', (tester) async {
    await openSheet(tester);
    await fillTitle(tester, 'Pintar');
    await tapText(tester, 'Amanhã');
    await tapText(tester, 'casa');
    await tapText(tester, 'Na estante');
    expect(core.sentTo('addTask'), containsPair('title', 'Pintar'));
    expect(core.sentTo('addTask'), containsPair('due', 'amanhã'));
    expect(core.sentTo('addTask'), containsPair('project', 'casa'));
    expect(core.sentTo('addTask'), containsPair('status', 'SHELF'));
    expect(find.text('Nova tarefa'), findsNothing);
  });

  testWidgets('sem título, não cria e continua aberto', (tester) async {
    await openSheet(tester);
    await tapText(tester, 'No carrinho');
    expect(core.calls, isEmpty);
    expect(find.text('Nova tarefa'), findsOneWidget);
  });

  testWidgets('periódica: recusa intervalo fora do limite e usa o atalho', (tester) async {
    await openSheet(tester);
    await fillTitle(tester, 'Regar');
    await tapText(tester, 'Periódica');
    expect(find.text('Sem prazo'), findsNothing, reason: 'o prazo vem da repetição');
    await fillField(tester, 'Intervalo (dias)', '1');
    await tapText(tester, 'No carrinho');
    expect(find.text('Informe um número entre 2 e 3650 dias'), findsOneWidget);
    expect(core.calls, isEmpty);

    await tapText(tester, '7d');
    await tester.tap(find.textContaining('Amanhã · '));
    await tester.pump();
    await tapText(tester, 'No carrinho');
    final tomorrow = DateUtils.addDaysToDate(DateUtils.dateOnly(DateTime.now()), 1);
    expect(core.sentTo('addTask'), containsPair('repeat_every_days', 7));
    expect(core.sentTo('addTask'), containsPair('repeat_anchor', isoDay(tomorrow)));
    expect(core.sentTo('addTask'), containsPair('due', null));
  });

  testWidgets('intervalo longo escolhe o início no calendário', (tester) async {
    await openSheet(tester);
    await fillTitle(tester, 'Revisão do carro');
    await tapText(tester, 'Periódica');
    await fillField(tester, 'Intervalo (dias)', '180');
    await tapText(tester, 'Escolher data');
    expect(find.byType(DatePickerDialog), findsOneWidget);
    await tapText(tester, 'OK');
    await tapText(tester, 'No carrinho');
    expect(core.sentTo('addTask'), containsPair('repeat_anchor', isoDay(DateTime.now())));
  });

  testWidgets('acima do limite do carrinho, avisa depois de criar', (tester) async {
    core.overflow = {'message': 'Carrinho com 8 tarefas, e o limite é 7.', 'task_id': 3, 'task_title': 'Antiga'};
    await openSheet(tester);
    await fillTitle(tester, 'Mais uma');
    await tapText(tester, 'No carrinho');
    expect(find.text('Carrinho com 8 tarefas, e o limite é 7.'), findsOneWidget);
  });

  testWidgets('edição: troca a data no calendário e apaga', (tester) async {
    // O calendário só vai do ano passado a cinco anos à frente.
    final year = DateTime.now().year;
    final task = {'id': 9, 'title': 'Pagar', 'status': 'CART', 'daily': false, 'due_date': '$year-12-24', 'working_agents': <String>[]};
    await openSheet(tester, task: task);
    await tapText(tester, '24/12');
    await tapText(tester, '28');
    await tapText(tester, 'OK');
    expect(find.text(dueText(DateTime(year, 12, 28))), findsOneWidget);
    await tapText(tester, 'Salvar');
    expect(core.sentTo('editTask'), containsPair('due', '$year-12-28'));

    await openSheet(tester, task: task);
    await tapText(tester, 'Apagar');
    expect(core.sentTo('deleteTask'), {'id': 9});
  });

  test('a próxima data periódica cai na grade do intervalo', () {
    final from = DateTime(2026, 12, 22);
    expect(nextPeriodicOnOrAfter(DateTime(2026, 12, 1), 7, from), from);
    expect(nextPeriodicOnOrAfter(DateTime(2026, 12, 2), 7, from), DateTime(2026, 12, 23));
    expect(nextPeriodicOnOrAfter(DateTime(2027, 1, 5), 7, from), DateTime(2027, 1, 5));
  });
}
