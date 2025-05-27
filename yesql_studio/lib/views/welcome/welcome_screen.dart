import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/router.dart';
import 'package:yesql_studio/ui/button.dart';

import '../../data/server.dart';
import '../../riverpods/server_provider.dart';
import '../../ui/spacer.dart';

class WelcomeScreen extends ConsumerStatefulWidget {
  const WelcomeScreen({super.key});

  @override
  ConsumerState<WelcomeScreen> createState() => _WelcomeScreenState();
}

class _WelcomeScreenState extends ConsumerState<WelcomeScreen> {
  @override
  void initState() {
    super.initState();
    windowManager.setSize(Size(800, 600));
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Padding(
        padding: const EdgeInsets.all(36),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              crossAxisAlignment: CrossAxisAlignment.center,
              children: [
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text("YeSQL Studio", style: AppFonts.title),
                    Text(
                      "...nobody can say no to YeSQL ;)",
                      style: AppFonts.note,
                    ),
                  ],
                ),
                PhosphorIcon(
                  PhosphorIconsRegular.database,
                  color: AppColors.orange,
                  size: 64,
                ),
              ],
            ),
            const WidgetSpacer(height: 32),
            Text("Database servers", style: AppFonts.subtitle),
            const WidgetSpacer(),
            Expanded(
              child: SingleChildScrollView(
                child: Column(
                  children: [
                    _databaseTile(
                      Server(
                        name: "Database 1",
                        host: "localhost",
                        port: 1234,
                        user: "",
                        password: "",
                      ),
                    ),
                    _databaseTile(
                      Server(
                        name: "Database 2",
                        host: "localhost",
                        port: 1234,
                        user: "",
                        password: "",
                      ),
                    ),
                    _databaseTile(
                      Server(
                        name: "Database 3",
                        host: "localhost",
                        port: 1234,
                        user: "",
                        password: "",
                      ),
                    ),
                  ],
                ),
              ),
            ),
            SizedBox(
              height: 64,
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  Button(
                    variant: ButtonVariant.mainButtonRound,
                    width: 180,
                    text: "Add new server",
                    icon: PhosphorIcon(PhosphorIconsBold.plusCircle),
                    onPressed: () => _showAddDatabaseDialog(),
                  ),
                  const WidgetSpacer(width: 12),
                  Button(
                    variant: ButtonVariant.secondaryButtonRound,
                    width: 200,
                    text: "Settings",
                    icon: PhosphorIcon(PhosphorIconsBold.gear),
                    onPressed: () {},
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _databaseTile(Server server) => GestureDetector(
    onTap: () async {
      await ref.read(serverProvider.notifier).useServer(server.name);
      Navigator.of(context).pushReplacementNamed(AppRouter.studio);
    },
    child: Container(
      padding: const EdgeInsets.all(16),
      margin: const EdgeInsets.only(bottom: 12),
      width: double.infinity,
      decoration: BoxDecoration(
        color: AppColors.background,
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(server.name, style: AppFonts.text),
              Text("${server.host}:${server.port}", style: AppFonts.info),
            ],
          ),
          Padding(
            padding: const EdgeInsets.only(right: 6),
            child: PhosphorIcon(
              PhosphorIconsBold.arrowRight,
              color: AppColors.disabled,
              size: 24,
            ),
          ),
        ],
      ),
    ),
  );

  void _showAddDatabaseDialog() {
    showDialog(context: context, builder: (context) => AlertDialog(icon: PhosphorIcon(
      PhosphorIconsRegular.database,
      color: AppColors.orange,
      size: 18,
    ), title: Text("Add server", style: AppFonts.subtitle), actions: [
      Button(
        variant: ButtonVariant.mainButtonRound,
        width: 100,
        text: "Save",
        icon: PhosphorIcon(PhosphorIconsBold.plusCircle),
        onPressed: () => _showAddDatabaseDialog(),
      ),
      Button(
        variant: ButtonVariant.secondaryButtonRound,
        width: 100,
        text: "Cancel",
        icon: PhosphorIcon(PhosphorIconsBold.xCircle),
        onPressed: () => Navigator.of(context).pop(),
      ),
    ], content: Column(children: [])));
  }
}
