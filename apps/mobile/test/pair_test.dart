// Pareamento com o PC: colar o código, falhar, sincronizar e desparear.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/attention.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(() {
    core.reset();
    // Sem resposta do lado Android, o pareamento ficaria esperando o agendamento dos avisos.
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(attentionChannel, (_) async => null);
  });

  Future<ArcaStore> openPairing(WidgetTester tester) async {
    useTallScreen(tester);
    final store = ArcaStore();
    await openFrom(tester, (context) => openPair(context, store));
    return store;
  }

  Future<void> paste(WidgetTester tester, String code) async {
    await tapText(tester, 'Colar código');
    await tester.enterText(find.byType(TextField), code);
    await tapText(tester, 'Parear');
  }

  testWidgets('colar o código pareia, sincroniza e volta', (tester) async {
    core.syncResults = [
      {'peer': 'PC da sala', 'ok': true},
    ];
    final store = await openPairing(tester);
    await paste(tester, '{"arca":1}');
    expect(core.sentTo('pair'), {'code': '{"arca":1}'});
    expect(core.calls.last.$1, 'syncNow');
    expect(store.lastSyncOk, isTrue);
    expect(find.text('Pareado. A sincronização agora é automática.'), findsOneWidget);
    expect(find.text('Parear com o PC'), findsNothing);
  });

  testWidgets('código recusado mostra o erro e fica na tela; cancelar não envia', (tester) async {
    await openPairing(tester);
    await tapText(tester, 'Colar código');
    await tapText(tester, 'Cancelar');
    expect(core.calls, isEmpty);
    core.failure = 'Código de pareamento inválido';
    await paste(tester, 'xyz');
    expect(find.text('Código de pareamento inválido'), findsOneWidget);
    expect(find.text('Parear com o PC'), findsOneWidget);
  });

  testWidgets('o cartão do PC sincroniza na hora, diz quando falhou e desfaz o pareamento', (tester) async {
    core.peersJson = [peer()];
    core.syncResults = [
      {'peer': 'PC da sala', 'ok': false, 'error': 'desligado'},
    ];
    final store = ArcaStore();
    await store.loadPeers();
    await pumpScreen(
      tester,
      ListenableBuilder(
        listenable: store,
        builder: (_, _) => Column(children: [for (final p in store.peers) PeerCard(store: store, peer: p)]),
      ),
    );
    expect(find.text('nunca sincronizado'), findsOneWidget);
    // Depois de sincronizar, `reload` limpa `error`; o cartão continua dizendo que falhou.
    await tapText(tester, 'Agora');
    expect(store.lastSyncOk, isFalse);
    expect(find.text('sem conexão agora · nunca sincronizado'), findsOneWidget);

    await tester.tap(find.byTooltip('Opções'));
    await tester.pumpAndSettle();
    await tapText(tester, 'Desparear');
    expect(core.sentTo('unpair'), {'device': 'd1'});
    expect(find.byType(PeerCard), findsNothing);
  });

  test('o cartão usa o primeiro endereço e a idade da última sincronização', () {
    String label(Duration ago) =>
        Peer.fromJson(peer(lastSyncedAt: DateTime.now().subtract(ago).toIso8601String().substring(0, 19).replaceFirst('T', ' '))).lastSyncedLabel;
    expect(Peer.fromJson(peer()).primaryUrl, 'http://pc:7377');
    expect(label(Duration.zero), 'sincronizado agora');
    expect(label(const Duration(minutes: 5, seconds: 5)), 'sincronizado há 5 min');
    expect(label(const Duration(hours: 3, minutes: 1)), 'sincronizado há 3 h');
    expect(label(const Duration(days: 2, minutes: 1)), 'sincronizado há 2 dias');
  });
}
