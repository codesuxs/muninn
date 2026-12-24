use sqlx::{
    Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::time::Duration;

#[tokio::test]
#[ignore = "requires the development Compose database, run just test-db"]
async fn postgres_compatibility() -> Result<(), Box<dyn std::error::Error>> {
    let options = PgConnectOptions::new_without_pgpass()
        .host("127.0.0.1")
        .port(5432)
        .username("muninn")
        .database("muninn")
        .password(&std::env::var("POSTGRES_PASSWORD")?);

    tokio::time::timeout(Duration::from_secs(10), async {
        let secure = options.clone().ssl_mode(PgSslMode::VerifyFull);
        let mut connection = if let Some(cert) = std::env::var_os("MUNINN_TEST_CA") {
            PgConnection::connect_with(&secure.ssl_root_cert(cert)).await?
        } else {
            // The loopback development profile has no server certificate.
            assert!(matches!(
                PgConnection::connect_with(&secure).await,
                Err(sqlx::Error::Tls(_))
            ));
            PgConnection::connect_with(&options.ssl_mode(PgSslMode::Disable)).await?
        };
        let major: i32 =
            sqlx::query_scalar("SELECT current_setting('server_version_num')::int / 10000")
                .fetch_one(&mut connection)
                .await?;
        assert_eq!(major, 17);
        connection.close().await
    })
    .await??;
    Ok(())
}
