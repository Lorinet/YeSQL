import 'package:flutter/material.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/app.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await windowManager.ensureInitialized();
  runApp(const YeSQLStudioApp());
}


