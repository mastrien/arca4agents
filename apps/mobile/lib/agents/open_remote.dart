import 'package:flutter/material.dart';
import 'package:url_launcher/url_launcher.dart';


/// Abre a sessão no controle remoto nativo do agente. O link do claude.ai abre o app do Claude
/// quando ele está instalado; senão, o navegador.
Future<void> openRemote(BuildContext context, String url) async {
  final messenger = ScaffoldMessenger.of(context);
  final ok = await launchUrl(Uri.parse(url), mode: LaunchMode.externalApplication).catchError((_) => false);
  if (!ok) messenger.showSnackBar(const SnackBar(content: Text('Não consegui abrir o link.')));
}
