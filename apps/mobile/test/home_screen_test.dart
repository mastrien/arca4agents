// A navegação do app: abas, o botão de adicionar de cada uma e os avisos do topo.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/main.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.reset);

  Future<ArcaStore> pumpApp(WidgetTester tester) async {
    useTallScreen(tester);
    final store = ArcaStore();
    await store.reload();
    await tester.pumpWidget(ArcaApp(store: store));
    await tester.pumpAndSettle();
    return store;
  }

  Finder tab(String label) => find.descendant(of: find.byType(NavigationBar), matching: find.text(label));

  testWidgets('cada aba abre a sua tela', (tester) async {
    await pumpApp(tester);
    expect(find.byType(TasksScreen), findsOneWidget);
    await tester.tap(tab('Datas'));
    await tester.pumpAndSettle();
    expect(find.byType(DatesScreen), findsOneWidget);
    await tester.tap(tab('Agentes'));
    await tester.pumpAndSettle();
    expect(find.byType(AgentsScreen), findsOneWidget);
    expect(find.byType(FloatingActionButton), findsNothing);
    await tester.tap(tab('Mais'));
    await tester.pumpAndSettle();
    expect(find.byType(MoreScreen), findsOneWidget);
  });

  testWidgets('o botão + cria o que a aba mostra', (tester) async {
    await pumpApp(tester);
    Future<void> expectAdds(String tooltip, String title) async {
      await tester.tap(find.byTooltip(tooltip));
      await tester.pumpAndSettle();
      expect(find.text(title), findsOneWidget);
      await tapText(tester, 'Cancelar');
    }

    await expectAdds('Nova tarefa', 'Nova tarefa');
    await tester.tap(tab('Datas'));
    await tester.pumpAndSettle();
    await expectAdds('Nova data', 'Nova data / evento');
    await tapText(tester, 'Aniversários');
    await expectAdds('Novo aniversário', 'Novo aniversário');
  });

  testWidgets('o erro aparece no topo até o OK', (tester) async {
    final store = await pumpApp(tester);
    store.reportError('sem espaço no disco');
    await tester.pump();
    expect(find.text('sem espaço no disco'), findsOneWidget);
    await tapText(tester, 'OK');
    expect(find.text('sem espaço no disco'), findsNothing);
  });

  testWidgets('a faixa de datas próximas leva à aba Datas', (tester) async {
    core.boardJson['upcoming_soon'] = [upcoming(1, 'event', 'Consulta', 0)];
    await pumpApp(tester);
    await tester.tap(find.byType(UpcomingStrip));
    await tester.pumpAndSettle();
    expect(find.byType(DatesScreen), findsOneWidget);
  });
}
