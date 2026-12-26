import 'dart:convert';

import 'package:flutter/services.dart';

import 'src/rust/api/arca.dart' as arca;

const MethodChannel attentionChannel = MethodChannel('com.mastrien.arca4agents/attention');

/// Ponte com as notificações e o agendamento do Android (`Attention.kt`). Fora dele, nada acontece.
class AttentionBridge {
  final MethodChannel channel;
  const AttentionBridge({this.channel = attentionChannel});

  Future<T?> _call<T>(String method, [Object? arguments]) async {
    try {
      return await channel.invokeMethod<T>(method, arguments);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  /// Pede a permissão de notificar, se ainda faltar.
  Future<bool> requestPermission() async => await _call<bool>('requestPermission') ?? false;

  Future<bool> permitted() async => await _call<bool>('permitted') ?? true;

  /// Liga ou desliga a sincronização com o app fechado.
  Future<void> schedule(bool on) => _call('schedule', on);

  /// `updates`: `attention::Updates` em JSON, como vem do núcleo.
  Future<void> show(String updates) => _call('show', updates);

  Future<void> done() => _call('done');

  /// Depois de uma sincronização: mostra o que passou a esperar o usuário e tira o que se resolveu.
  /// `results` vem de `syncNow`; sem nenhum PC alcançado, não há novidade. Um defeito aqui não
  /// pode parecer uma falha da sincronização.
  Future<void> afterSync(List<dynamic> results, {required bool visible}) async {
    if (!results.any((r) => r['ok'] == true)) return;
    try {
      if (await arca.attentionEnabled()) await show(await arca.attentionUpdates(visible: visible));
    } catch (_) {}
  }
}

/// A sincronização feita com o app fechado. Uma falha (fora de casa, PC desligado) fica em silêncio.
Future<void> syncInBackground(AttentionBridge bridge) async {
  if (!await arca.attentionEnabled()) return;
  await bridge.afterSync(jsonDecode(await arca.syncNow()) as List, visible: false);
}
