import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/router.dart';
import 'package:yesql_studio/ui/button.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/ui/text_box.dart';

import '../../data/server.dart';
import '../../riverpods/server_provider.dart';
import '../../ui/spacer.dart';

class WelcomeScreen extends ConsumerStatefulWidget {
  const WelcomeScreen({super.key});

  @override
  ConsumerState<WelcomeScreen> createState() => _WelcomeScreenState();
}

class _WelcomeScreenState extends ConsumerState<WelcomeScreen> {
  FToast ftoast = FToast();

  @override
  void initState() {
    super.initState();
    windowManager.setSize(Size(800, 600));
    ftoast.init(context);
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
                child: ref
                    .watch(getServers)
                    .when(
                      data:
                          (servers) => Column(
                            children: [
                              for (Server server in servers) ...[
                                _databaseTile(server),
                              ],
                            ],
                          ),
                      loading: () => const CircularProgressIndicator(),
                      error: (err, _) => Text(err.toString()),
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
      try {
        await ref.read(useServer(server.name).future);
        Navigator.of(context).pushReplacementNamed(AppRouter.studio);
      } catch (err) {
        ftoast.showToast(child: Popup(success: false, text: err.toString()));
      }
    },
    child: Container(
      padding: const EdgeInsets.all(16),
      margin: const EdgeInsets.only(bottom: 12),
      width: double.infinity,
      decoration: BoxDecoration(
        color: AppColors.backgroundPopup,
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
    TextEditingController nameController = TextEditingController();
    TextEditingController hostController = TextEditingController();
    TextEditingController portController = TextEditingController(text: "1234");
    showDialog(
      context: context,
      builder:
          (context) => StatefulBuilder(
            builder:
                (context, setState) => AlertDialog(
                  icon: PhosphorIcon(
                    PhosphorIconsRegular.database,
                    color: AppColors.green,
                    size: 36,
                  ),
                  title: Text("Add server", style: AppFonts.subtitle),
                  actionsAlignment: MainAxisAlignment.center,
                  actions: [
                    Button(
                      variant: ButtonVariant.mainButtonRound,
                      width: 120,
                      text: "Save",
                      icon: PhosphorIcon(PhosphorIconsBold.plusCircle),
                      onPressed: () async {
                        try {
                          await ref.read(
                            addServer(
                              Server(
                                name: nameController.text,
                                host: hostController.text,
                                port: int.parse(portController.text),
                                user: "",
                                password: "",
                              ),
                            ).future,
                          );
                          ftoast.showToast(
                            child: Popup(
                              success: true,
                              text: "Database added successfully!",
                            ),
                          );
                          Navigator.of(context).pop();
                        } catch (err) {
                          ftoast.showToast(
                            child: Popup(success: false, text: err.toString()),
                          );
                        }
                      },
                    ),
                    Button(
                      variant: ButtonVariant.secondaryButtonRound,
                      width: 120,
                      text: "Cancel",
                      icon: PhosphorIcon(PhosphorIconsBold.xCircle),
                      onPressed: () => Navigator.of(context).pop(),
                    ),
                  ],
                  content: SizedBox(
                    height: 180,
                    width: 300,
                    child: Column(
                      children: [
                        CustomTextBox(
                          controller: nameController,
                          label: "Name",
                        ),
                        const WidgetSpacer(),
                        CustomTextBox(
                          controller: hostController,
                          label: "Host",
                          font: "Fira Code",
                        ),
                        const WidgetSpacer(),
                        CustomTextBox(
                          controller: portController,
                          label: "Port",
                          keyboardType: TextInputType.number,
                          font: "FiraCode",
                          formatters: [
                            FilteringTextInputFormatter.allow(RegExp(r'[0-9]')),
                            FilteringTextInputFormatter.digitsOnly,
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
          ),
    );
  }
}
