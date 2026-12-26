import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/attention.dart';
import 'package:mobile/decisions.dart';
import 'package:mobile/main.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

/// Núcleo de mentira: só o que os avisos usam. O resto lança.
class _Core implements RustLibApi {
  bool enabled = false;
  bool reachable = true;
  bool broken = false;
  int syncs = 0;
  final visible = <bool>[];
  List<Map<String, dynamic>> paired = [];

  @override
  Future<bool> crateApiArcaAttentionEnabled() async => enabled;

  @override
  Future<void> crateApiArcaSetAttentionEnabled({required bool enabled}) async => this.enabled = enabled;

  @override
  Future<String> crateApiArcaAttentionUpdates({required bool visible}) async {
    if (broken) throw StateError('quebrou');
    this.visible.add(visible);
    return '{"post":[],"keep":[]}';
  }

  @override
  Future<String> crateApiArcaSyncNow() async {
    syncs++;
    return jsonEncode([
      {'peer': 'velho', 'ok': false, 'error': 'desligado'},
      {'peer': 'pc', 'ok': reachable, 'error': reachable ? null : 'fora de casa'},
    ]);
  }

  @override
  Future<String> crateApiArcaPeers() async => jsonEncode(paired);

  @override
  Future<void> crateApiArcaUnpair({required String device}) async => paired = [];

  @override
  Future<String> crateApiArcaPair({required String code}) async {
    paired = [_pc];
    return '{}';
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => throw UnimplementedError('${invocation.memberName}');
}

const _pc = {'device': 'd', 'name': 'pc', 'url': 'http://pc:7377', 'last_synced_at': null};

Board _board() => Board.fromJson({
      'today': '2026-12-22',
      for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: const [],
    });

class _Store extends ArcaStore {
  _Store() {
    board = _board();
    peers = [Peer.fromJson(_pc)];
  }

  @override
  bool get canNotify => true;

  @override
  Future<void> reload() async {}

  @override
  Future<DecisionView> getDecision(int id) async => throw 'decisão $id';
}

void main() {
  late _Core core;
  late List<MethodCall> calls;
  bool allow = true;
  setUpAll(() {
    core = _Core();
    RustLib.initMock(api: core);
  });

  setUp(() {
    core
      ..enabled = false
      ..reachable = true
      ..broken = false
      ..syncs = 0
      ..paired = [_pc];
    core.visible.clear();
    calls = [];
    allow = true;
    TestWidgetsFlutterBinding.ensureInitialized();
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(attentionChannel, (call) async {
      calls.add(call);
      return call.method == 'requestPermission' || call.method == 'permitted' ? allow : null;
    });
  });

  List<String> names() => calls.map((c) => c.method).toList();
  Object? scheduled() => calls.lastWhere((c) => c.method == 'schedule').arguments;

  test('com o app fechado, sincroniza e avisa só com a opção ligada e algum PC alcançado', () async {
    await syncInBackground(const AttentionBridge());
    expect(core.syncs, 0);

    core.enabled = true;
    await syncInBackground(const AttentionBridge());
    expect(core.syncs, 1);
    expect(core.visible, [false]);
    expect(names(), ['show']);

    core.reachable = false;
    await syncInBackground(const AttentionBridge());
    expect(core.syncs, 2);
    expect(names(), ['show'], reason: 'fora de casa, nada muda');
  });

  testWidgets('ligar pede a permissão e agenda; desligar cancela', (tester) async {
    final store = _Store();
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: ListenableBuilder(listenable: store, builder: (_, _) => MoreScreen(store: store))),
    ));
    final tile = find.widgetWithText(SwitchListTile, 'Avisar quando um agente esperar você');
    bool on() => tester.widget<SwitchListTile>(tile).value;
    expect(on(), isFalse);
    expect(find.textContaining('15 minutos'), findsOneWidget);
    expect(calls, isEmpty, reason: 'a permissão só é pedida ao ligar');

    allow = false;
    await tester.ensureVisible(tile);
    await tester.tap(tile);
    await tester.pumpAndSettle();
    expect(on(), isFalse);
    expect(core.enabled, isFalse);
    expect(names(), ['requestPermission']);
    expect(find.textContaining('não deixou o Arca notificar'), findsOneWidget);

    allow = true;
    await tester.tap(tile);
    await tester.pumpAndSettle();
    expect(on(), isTrue);
    expect(core.enabled, isTrue);
    expect(scheduled(), true);
    expect(find.textContaining('não deixou o Arca notificar'), findsNothing);

    await tester.tap(tile);
    await tester.pumpAndSettle();
    expect(on(), isFalse);
    expect(core.enabled, isFalse);
    expect(scheduled(), false);
  });

  testWidgets('sem PC pareado, não dá para ligar', (tester) async {
    final store = _Store()..peers = [];
    await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: Scaffold(body: MoreScreen(store: store))));
    expect(tester.widget<SwitchListTile>(find.byType(SwitchListTile)).onChanged, isNull);
    expect(find.text('Pareie com o PC para usar.'), findsOneWidget);
  });

  test('o agendamento acompanha o pareamento', () async {
    final store = _Store();
    core.enabled = true;
    await store.loadAttention();
    expect(scheduled(), true);
    await store.unpair('d');
    expect(scheduled(), false);
    await store.pair('x');
    expect(scheduled(), true);
  });

  test('a permissão retirada no sistema desliga a opção', () async {
    final store = _Store();
    core.enabled = true;
    allow = false;
    await store.loadAttention();
    expect(store.notifyAttention, isFalse);
    expect(core.enabled, isFalse);
    expect(store.attentionProblem, contains('não deixou'));
    expect(scheduled(), false);
  });

  testWidgets('a sincronização do app avisa só fora da tela', (tester) async {
    final store = _Store();
    core.enabled = true;
    await store.sync(quiet: true);
    for (final state in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) {
      tester.binding.handleAppLifecycleStateChanged(state);
      await store.sync(quiet: true);
    }
    expect(core.visible, [true, true, false, false]);
    expect(store.lastSyncOk, isFalse, reason: 'um dos dois PCs está desligado');

    core.broken = true;
    await store.sync();
    expect(store.error, isNot(contains('quebrou')));
    for (final state in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) {
      tester.binding.handleAppLifecycleStateChanged(state);
    }
  });

  testWidgets('tocar no aviso abre a aba Agentes ou a decisão', (tester) async {
    final store = _Store();
    await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: HomeScreen(store: store)));
    Future<void> tap(String route) async {
      await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        'com.mastrien.arca4agents/widgets',
        const StandardMethodCodec().encodeMethodCall(MethodCall('onRoute', route)),
        (_) {},
      );
      await tester.pumpAndSettle();
    }

    await tap('decision:7');
    expect(tester.widget<DecisionDetailScreen>(find.byType(DecisionDetailScreen)).decisionId, 7);
    await tap('decision:8');
    expect(tester.widget<DecisionDetailScreen>(find.byType(DecisionDetailScreen)).decisionId, 8);
    // Com a decisão aberta por cima, o aviso de uma sessão volta para a aba.
    await tap('agents');
    expect(find.byType(DecisionDetailScreen), findsNothing);
    expect(find.byType(AgentsScreen), findsOneWidget);
    await tap('decision:x');
    expect(find.byType(DecisionDetailScreen), findsNothing);
  });
}
